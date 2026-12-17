"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");
const Faces = require("../dist/faces.js");

/* Run #10 lane C2 — FACES COMPLETION on the desktop: the shared
 * comment panels for the five surfaces Lane C built Core roads
 * for, the Commons business thread box, and the rendered
 * Centre room. Fixtures are plainly fake and shaped exactly as
 * core/src/routes/comments.rs, directory.rs, centre.rs and
 * table.rs shape their answers. */

const RAW_COMMENT = {
  comment_id: "c-1", surface: "work", target_id: "w-1", target_owner: "fixture-dame",
  parent_comment_id: null, body: "I can take the morning shift.", author_identity: "fixture-knight",
  created_at_unix: 1795000100, held: false, signature: "sig",
};
const RAW_HELD = { ...RAW_COMMENT, comment_id: "c-2", body: "Held words.", author_identity: "fixture-troll", held: true };

test("thread roads: one base path per surface, held and place on the same thread", () => {
  assert.equal(Faces.commentsBasePath("herald", "pub 1"), "/api/v1/herald/publications/pub%201/comments");
  assert.equal(Faces.commentsBasePath("harp", "show-1"), "/api/v1/harp/shows/show-1/comments");
  assert.equal(Faces.commentsBasePath("library", "pic-1"), "/api/v1/library/plaza/pic-1/comments");
  assert.equal(Faces.commentsBasePath("work", "w-1"), "/api/v1/work/w-1/comments");
  assert.equal(Faces.commentsBasePath("forge", "fixture-knight", "my repo"), "/api/v1/forge/repos/fixture-knight/my%20repo/comments");
  assert.equal(Faces.commentsHeldPath("work", "w-1"), "/api/v1/work/w-1/comments/held");
  assert.equal(Faces.commentsPlacePath("forge", "fixture-knight", "repo", "c 9"), "/api/v1/forge/repos/fixture-knight/repo/comments/c%209/place");
  assert.equal(Faces.commentsBasePath("nowhere", "x"), "");
});

test("thread views shape a comment in Ivy's shape, held and parent carried", () => {
  const view = Faces.threadCommentView(RAW_COMMENT);
  assert.deepEqual(view, {
    id: "c-1", surface: "work", targetId: "w-1", owner: "fixture-dame", parentId: null,
    body: "I can take the morning shift.", author: "fixture-knight", at: 1795000100, held: false,
  });
  const held = Faces.threadCommentsView([RAW_COMMENT, RAW_HELD]);
  assert.equal(held.length, 2);
  assert.equal(held[1].held, true);
  assert.deepEqual(Faces.threadCommentsView(null), []);
  assert.equal(Faces.threadCommentView(null), null);
});

test("speaking and the valve carry the Core's exact bodies", () => {
  assert.deepEqual(Faces.threadCommentRequest("  hello  ", null), { body: "hello" });
  assert.deepEqual(Faces.threadCommentRequest("reply", "c-1"), { body: "reply", parent_comment_id: "c-1" });
  assert.deepEqual(Faces.threadPlaceRequest(true), { place: true });
  assert.deepEqual(Faces.threadPlaceRequest(false), { place: false });
});

function fakeThreadFaces() {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, p, body) => {
      calls.push([method, p, body]);
      if (p.endsWith("/held")) return [RAW_HELD];
      if (p.endsWith("/place")) return { ...RAW_HELD, held: false };
      if (method === "POST") return RAW_COMMENT;
      return [RAW_COMMENT];
    },
    rawRequest: async () => { throw new Error("no raw"); },
  });
  return { calls, faces };
}

test("the faces client rides all five surfaces' roads in order", async () => {
  const { calls, faces } = fakeThreadFaces();
  const read = await faces.threadComments("herald", "pub-1");
  assert.equal(read[0].author, "fixture-knight");
  await faces.threadPostComment("harp", "show-1", "", "  Lovely show. ", null);
  const held = await faces.threadHeldComments("library", "pic-1");
  assert.equal(held[0].held, true);
  const placed = await faces.threadPlaceComment("work", "w-1", "", "c-2", true);
  assert.equal(placed.held, false);
  await faces.threadComments("forge", "fixture-knight", "repo");
  assert.deepEqual(calls, [
    ["GET", "/api/v1/herald/publications/pub-1/comments", null],
    ["POST", "/api/v1/harp/shows/show-1/comments", { body: "Lovely show." }],
    ["GET", "/api/v1/library/plaza/pic-1/comments/held", null],
    ["POST", "/api/v1/work/w-1/comments/c-2/place", { place: true }],
    ["GET", "/api/v1/forge/repos/fixture-knight/repo/comments", null],
  ]);
});

test("the panel words follow the post-sweep standard", () => {
  assert.equal(Faces.COMMENT_BOX_LABEL, "Add a comment");
  assert.equal(Faces.COMMENT_EMPTY_WORDS, "Write a comment first — the comment box is empty.");
  assert.match(Faces.COMMENT_HELD_LINE, /Release one to publish it/);
  assert.match(Faces.COMMENTS_INTRO, /^Comments — /);
});

/* ---- The Commons business thread ---- */

const RAW_BIZ_THREAD = {
  biz_id: "biz-1", materialized: true, topic_id: "t-1", count: 2,
  comments: [
    { post_id: "p-1", comment_no: 1, author: "fixture-knight", body: "Good bread.", created_at_unix: 100, held: false, state: "standing", state_words: "", collapsed: false, correction: false, correction_label: null, marks: {} },
    { post_id: "p-2", comment_no: 2, author: "fixture-dame", body: null, created_at_unix: 200, held: false, state: "removed", state_words: "This comment was removed by the Table.", collapsed: false, correction: true, correction_label: "Correction proposed", marks: { flag: 1 } },
  ],
};

test("business thread views: an unfounded thread is honest-empty; a removed comment shows no body", () => {
  assert.deepEqual(Faces.businessThreadView({ biz_id: "b", materialized: false, comments: [] }),
    { bizId: "b", materialized: false, topicId: null, count: 0, comments: [] });
  const view = Faces.businessThreadView(RAW_BIZ_THREAD);
  assert.equal(view.count, 2);
  assert.equal(view.comments[0].body, "Good bread.");
  assert.equal(view.comments[1].body, null);
  assert.equal(view.comments[1].state, "removed");
  assert.equal(view.comments[1].correctionLabel, "Correction proposed");
  assert.deepEqual(Faces.businessCommentRequest("  words ", true), { body: "words", correction: true });
  assert.deepEqual(Faces.businessMarkRequest("flag"), { mark: "flag" });
});

test("business roads: read, speak (founding), and flag ride the directory roads", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, p, body) => {
      calls.push([method, p, body]);
      if (method === "POST" && p.endsWith("/comments")) return { biz_id: "biz-1", materialized: true, topic_id: "t-1", comment: RAW_BIZ_THREAD.comments[0] };
      if (method === "POST") return { marked: true };
      return RAW_BIZ_THREAD;
    },
    rawRequest: async () => { throw new Error("no raw"); },
  });
  const thread = await faces.businessComments("biz-1");
  assert.equal(thread.comments.length, 2);
  const spoken = await faces.businessPostComment("biz-1", "Good bread.", false);
  assert.equal(spoken.materialized, true);
  assert.equal(spoken.comment.postId, "p-1");
  await faces.businessMarkComment("biz-1", "p-1", "flag");
  assert.deepEqual(calls, [
    ["GET", "/api/v1/directory/businesses/biz-1/comments", null],
    ["POST", "/api/v1/directory/businesses/biz-1/comments", { body: "Good bread.", correction: false }],
    ["POST", "/api/v1/directory/businesses/biz-1/comments/p-1/mark", { mark: "flag" }],
  ]);
});

/* ---- The Centre's seat ---- */

const TABLE_ANSWER = {
  member: "fixture-knight", seated: true, seats: ["fixture-knight", "fixture-dame"], duty: [],
  cases: [
    { id: 1, message_id: 9, from: "fixture-dame", body: "ripe words", flagged_by: "fixture-knight", status: "open", kind: "", votes: [], weighed_and_cleared: false },
    { id: 2, message_id: 10, from: "fixture-knight", body: "my own words", flagged_by: "fixture-dame", status: "open", kind: "", votes: [], weighed_and_cleared: false },
    { id: 3, message_id: 11, from: "fixture-dame", body: "voted words", flagged_by: "fixture-knight", status: "open", kind: "hunt", votes: [{ member: "fixture-knight", verdict: "keep", reason: "read it", ground: null }], weighed_and_cleared: false },
    { id: 4, message_id: 12, from: "fixture-dame", body: "cleared words", flagged_by: "fixture-knight", status: "kept", kind: "", votes: [], weighed_and_cleared: true },
  ],
  ledger: [{ seq: 1, kind: "verdict", case_id: 4, actor: "fixture-dame", verdict: "keep" }],
};

test("centre table view: the stamp, the open list, and who may judge", () => {
  const view = Faces.centreTableView(TABLE_ANSWER);
  assert.equal(view.member, "fixture-knight");
  assert.equal(view.seated, true);
  assert.equal(view.openCases.length, 3);
  assert.equal(view.decidedCases.length, 1);
  assert.match(view.decidedCases[0].verdictWords, /Weighed and cleared/);
  assert.equal(view.openCases[0].judgeBlock, "");
  assert.equal(view.openCases[0].canCast, true);
  assert.equal(view.openCases[1].judgeBlock, "Your own words. You do not judge them.");
  assert.equal(view.openCases[2].judgeBlock, "Your verdict is already spoken.");
  assert.equal(view.openCases[2].canCast, false);
  assert.equal(view.ledger.count, 1);
});

test("centre table view: an unseated member reads plain words, not dead buttons", () => {
  const view = Faces.centreTableView({ ...TABLE_ANSWER, seated: false });
  assert.equal(view.openCases[0].judgeBlock, "You are not seated. Take your seat at the Table to judge.");
  // A chapter's case is judged by its own bench: the founding seat line does not stand in its way.
  const chapter = Faces.centreJudgeBlock(
    { status: "open", from: "fixture-dame", votes: [], court: { kind: "chapter" } },
    "fixture-knight", false,
  );
  assert.equal(chapter, "");
});

test("centre verdict bodies: keep and cast carry no ground; a removal names its ground", () => {
  assert.deepEqual(Faces.centreVoteRequest(7, "keep", "read it"), { case_id: 7, verdict: "keep", reason: "read it" });
  assert.deepEqual(Faces.centreVoteRequest(7, "remove", "over the line", "targeted_harassment"),
    { case_id: 7, verdict: "remove", reason: "over the line", ground: "targeted_harassment" });
  assert.deepEqual(Faces.centreSeatRequest(true), { sit: true });
  assert.equal(Faces.centreGroundKey("Spam or fraud"), "spam_fraud");
  assert.equal(Faces.centreGroundPlain("kids_space"), "A kids'-space breach");
  assert.deepEqual(Faces.CENTRE_GROUNDS, ["Illegality", "Targeted harassment", "Spam or fraud", "A kids'-space breach", "Behind the wrong gate"]);
});

test("centre roads: table, vote, seat, dark, flag, ledger — exact paths and bodies", async () => {
  const calls = [];
  const faces = Faces.createFaces({
    authedRequest: async (method, p, body) => {
      calls.push([method, p, body]);
      if (p === "/api/v1/table") return TABLE_ANSWER;
      if (p === "/api/v1/centre/dark") throw new Error("No room by that name.");
      if (p === "/api/v1/centre/ledger") return { ledger: TABLE_ANSWER.ledger };
      return { ok: true };
    },
    rawRequest: async () => { throw new Error("no raw"); },
  });
  const table = await faces.centreTable();
  assert.equal(table.openCases.length, 3);
  await faces.centreVote(1, "cast", "behind the gate", null);
  await faces.centreSeat(false);
  const dark = await faces.centreDark();
  assert.equal(dark.standing, "none");
  assert.equal(dark.line, "No room by that name.");
  await faces.centreFlagDark(3);
  const ledger = await faces.centreLedger();
  assert.equal(ledger.count, 1);
  assert.deepEqual(calls, [
    ["GET", "/api/v1/table", null],
    ["POST", "/api/v1/table/vote", { case_id: 1, verdict: "cast", reason: "behind the gate" }],
    ["POST", "/api/v1/table/seat", { sit: false }],
    ["GET", "/api/v1/centre/dark", null],
    ["POST", "/api/v1/centre/dark/flag", { item_id: 3 }],
    ["GET", "/api/v1/centre/ledger", null],
  ]);
});

/* ---- The rendered faces (source pins, the A3 standard) ---- */

const app = fs.readFileSync(path.join(__dirname, "../dist/app.js"), "utf8");

test("the Centre room renders and is wired to its door", () => {
  assert.ok(app.includes("function renderCentreFace()"));
  assert.ok(app.includes('route === "centre") pageChanged = setPageHtml(el, routine, renderCentreFace()'));
  assert.ok(app.includes('if (route === "centre") bindCentreFace()'));
  assert.ok(app.includes('href="#/centre"'), "the Centre's detail panel names the room");
  assert.ok(app.includes("Take your seat") && app.includes("Leave the table"));
  assert.ok(app.includes("Cast to the Dark Side — lawful, but behind the gate"));
  assert.ok(app.includes("Flag — harassment is moderated even here"));
  assert.ok(app.includes("The public ledger"));
});

test("the thread panels render on the Work board and the Plaza wall, with labelled boxes", () => {
  assert.ok(app.includes('data-thread-open="work:${escapeHtml(p.id)}"'));
  assert.ok(app.includes('data-thread-open="wall:${escapeHtml(item.id)}"'));
  assert.ok(app.includes("data-thread-post=") && app.includes("data-thread-place="));
  assert.ok(app.includes("Release — publish this comment") && app.includes("Refuse — remove this comment"));
  assert.ok(app.includes("<span>${escapeHtml(FacesLib.COMMENT_BOX_LABEL)}</span>"), "the comment box carries a visible label");
});

test("the Commons business page renders its thread and comment box", () => {
  assert.ok(app.includes("commonsThreadHtml(b)"));
  assert.ok(app.includes('id="commons-comment-body"'));
  assert.ok(app.includes("BUSINESS_COMMENT_BOX_LABEL"));
  assert.ok(app.includes("This is a correction"));
  assert.ok(app.includes("data-commons-flag="));
  assert.ok(app.includes("Flagged. The Table will look at these words."));
  assert.ok(!app.includes("the first comment founds this business's thread.") || app.includes("commonsThreadHtml"), "the promise is now kept by a box, not just words");
});
