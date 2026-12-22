"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const ivy = require("../dist/ivy.js");

/* Fixtures shaped exactly as the Core's Ivy roads answer
 * (core/src/routes/ivy.rs): a FeedClip is the signed video record
 * flattened, plus mark_counts (the Ten Marks, raw) and
 * comment_count; a feed page is {items, next_cursor} with the
 * cursor "{created_at}:{video_id}". */

function clipJson(id, at, rise = 0, comments = 0) {
  return {
    video_id: id, title: `Clip ${id}`, description: `words ${id}`, format: "short",
    duration_seconds: 12, file_name: `${id}.mp4`, file_size_bytes: 1000,
    audience: "public", rights_attested: true, adult_content: false,
    author_identity: "ana.macksie.local", created_at_unix: at,
    width: 720, height: 1280, cover_file_name: null, held: false, signature: "sig",
    mark_counts: {
      rise, sink: 0, witness: 1, protect: 0, flag: 0,
      dispute: 0, appeal: 0, validate: 0, quarantine: 0, redeem: 0,
    },
    comment_count: comments,
  };
}

function pageJson(clips, nextCursor) {
  return { items: clips, next_cursor: nextCursor };
}

test("the feeds speak Following first, then Latest, and nothing else", () => {
  assert.deepEqual(ivy.FEEDS.map((f) => f.label), ["Following", "Latest"]);
  assert.equal(ivy.feedByKey("following").path, "/ivy/feed/following");
  assert.equal(ivy.feedByKey("latest").path, "/ivy/feed/latest");
  assert.equal(ivy.feedByKey("bogus").key, "following");
});

test("a feed page parses in the Core's shape", () => {
  const page = ivy.parseFeedPage(pageJson([clipJson("v2", 200, 3, 2), clipJson("v1", 100)], "100:v1"));
  assert.equal(page.items.length, 2);
  assert.equal(page.items[0].videoId, "v2");
  assert.equal(page.items[0].creator, "ana.macksie.local");
  assert.equal(page.items[0].caption, "Clip v2 · words v2");
  assert.equal(page.items[0].rise, 3);
  assert.equal(page.items[0].commentCount, 2);
  assert.equal(page.nextCursor, "100:v1");
  assert.equal(ivy.parseFeedPage(null).nextCursor, null);
  assert.deepEqual(ivy.parseFeedPage({}).items, []);
});

test("cursors parse and refuse garbage", () => {
  assert.deepEqual(ivy.parseCursor("123:abc"), { createdAt: 123, videoId: "abc" });
  assert.equal(ivy.parseCursor("abc"), null);
  assert.equal(ivy.parseCursor("123:"), null);
  assert.equal(ivy.parseCursor(":abc"), null);
  assert.equal(ivy.parseCursor(null), null);
  assert.equal(ivy.isValidCursor("5:v9"), true);
  assert.equal(ivy.isValidCursor("v9"), false);
});

test("paging appends without repeats and ends on a repeated cursor", () => {
  const feed = { items: [], nextCursor: null };
  const first = ivy.parseFeedPage(pageJson([clipJson("v3", 300), clipJson("v2", 200)], "200:v2"));
  assert.equal(ivy.appendPage(feed, first, null), 2);
  assert.equal(feed.nextCursor, "200:v2");
  const second = ivy.parseFeedPage(pageJson([clipJson("v2", 200), clipJson("v1", 100)], "100:v1"));
  assert.equal(ivy.appendPage(feed, second, "200:v2"), 1); // v2 never stands twice
  assert.deepEqual(feed.items.map((c) => c.videoId), ["v3", "v2", "v1"]);
  const loop = ivy.parseFeedPage(pageJson([clipJson("v0", 50)], "100:v1"));
  ivy.appendPage(feed, loop, "100:v1"); // hands back the spent cursor: the road ends
  assert.equal(feed.nextCursor, null);
});

test("load-more only near the end, with a road on", () => {
  const feed = { items: [], nextCursor: null };
  assert.equal(ivy.shouldLoadMore(feed, 0), false);
  ivy.appendPage(feed, ivy.parseFeedPage(pageJson(
    Array.from({ length: 10 }, (_, i) => clipJson(`v${i}`, i * 100)), "100:v1")), null);
  assert.equal(ivy.shouldLoadMore(feed, 0), false);
  assert.equal(ivy.shouldLoadMore(feed, 8), true);
  assert.equal(ivy.shouldLoadMore(feed, 9), true);
});

test("the Rise toggle moves the count and the Core's answer settles it", () => {
  const feed = { items: [], nextCursor: null };
  ivy.appendPage(feed, ivy.parseFeedPage(pageJson([clipJson("v1", 100)], null)), null);
  const risen = new Set();
  assert.equal(ivy.optimisticRise(feed, risen, "v1").rise, 1);
  assert.equal(risen.has("v1"), true);
  assert.equal(ivy.optimisticRise(feed, risen, "v1").rise, 0);
  assert.equal(risen.has("v1"), false);
  ivy.applyLikeResult(feed, risen, "v1", {
    video_id: "v1", mark: "rise", placed: true,
    counts: { rise: 7, sink: 1, witness: 0, protect: 0, flag: 0, dispute: 0, appeal: 0, validate: 0, quarantine: 0, redeem: 0 },
    viewer_marks: ["rise"],
  });
  assert.equal(feed.items[0].rise, 7);
  assert.equal(feed.items[0].markCounts.sink, 1);
  assert.equal(risen.has("v1"), true);
  assert.equal(ivy.optimisticRise(feed, risen, "nope"), null);
});

test("a posted comment raises the standing count", () => {
  const feed = { items: [], nextCursor: null };
  ivy.appendPage(feed, ivy.parseFeedPage(pageJson([clipJson("v1", 100)], null)), null);
  ivy.noteCommentPosted(feed, "v1");
  assert.equal(feed.items[0].commentCount, 1);
  assert.equal(ivy.noteCommentPosted(feed, "nope"), null);
});

test("follows parse, toggle by the Core's list, and refuse a self-follow first", () => {
  const follows = ivy.parseFollows({ follows: ["ana", "bo"] });
  assert.deepEqual(follows, ["ana", "bo"]);
  assert.equal(ivy.isFollowing(follows, "ana"), true);
  assert.equal(ivy.isFollowing(follows, "cy"), false);
  assert.equal(ivy.followProblem(follows, "me", "me"), "You cannot follow yourself.");
  assert.equal(ivy.followProblem(follows, "ana", "me"), null); // idempotent, like the Core
  assert.equal(ivy.followProblem(follows, "", "me"), "No creator was named.");
});

test("the preload window is the clip and its successor only", () => {
  const feed = { items: [], nextCursor: null };
  ivy.appendPage(feed, ivy.parseFeedPage(pageJson(
    [clipJson("v3", 300), clipJson("v2", 200), clipJson("v1", 100)], null)), null);
  assert.deepEqual(ivy.preloadWindow(feed.items, 0).map((c) => c.videoId), ["v3", "v2"]);
  assert.deepEqual(ivy.preloadWindow(feed.items, 2).map((c) => c.videoId), ["v1"]);
  assert.deepEqual(ivy.preloadWindow(feed.items, 5), []);
  assert.equal(ivy.prefetchTarget(feed.items, 0).videoId, "v2");
  assert.equal(ivy.prefetchTarget(feed.items, 2), null);
  assert.equal(ivy.RANGE_HEADER, "bytes=0-262143");
  assert.equal(ivy.streamPath("a b"), "/ivy/videos/a%20b/stream");
  assert.equal(ivy.publicStreamPath("a b"), "/ivy/public/videos/a%20b/stream");
  assert.equal(ivy.coverPath("v1"), "/ivy/videos/v1/cover");
  assert.equal(ivy.captionsPath("a b"), "/ivy/videos/a%20b/captions");
});

test("upload guards mirror the Core", () => {
  const base = { title: "T", fileName: "a.mp4", fileBytes: 100, durationSeconds: 12, audience: "private", rightsAttested: false };
  assert.equal(ivy.uploadProblem(base), null);
  assert.equal(ivy.uploadProblem({ ...base, audience: "public", rightsAttested: true }), null);
  assert.match(ivy.uploadProblem({ ...base, title: " " }), /title/);
  assert.match(ivy.uploadProblem({ ...base, fileName: "a.mov" }), /MP4/);
  assert.equal(ivy.MAX_VIDEO_BYTES, 2 * 1024 * 1024 * 1024);
  assert.match(ivy.uploadProblem({ ...base, fileBytes: ivy.MAX_VIDEO_BYTES + 1, durationSeconds: 6816 }), /2 GB/);
  // A feature film (Charade, 1,687,779,538 bytes, 6816 s) passes as a Saga.
  assert.equal(ivy.uploadProblem({ ...base, fileBytes: 1687779538, durationSeconds: 6816 }), null);
  // Metropolis runs 8937 s; past 4 hours is refused.
  assert.equal(ivy.uploadProblem({ ...base, fileBytes: 1510268771, durationSeconds: 8937 }), null);
  assert.match(ivy.uploadProblem({ ...base, durationSeconds: 4 * 60 * 60 + 1 }), /4 hours/);
  // Short clips keep their smaller caps.
  assert.equal(ivy.uploadProblem({ ...base, fileBytes: 64 * 1024 * 1024, durationSeconds: 30 }), null);
  assert.match(ivy.uploadProblem({ ...base, fileBytes: 64 * 1024 * 1024 + 1, durationSeconds: 30 }), /Glimpse can be up to 64 MB/);
  assert.match(ivy.uploadProblem({ ...base, fileBytes: 256 * 1024 * 1024 + 1, durationSeconds: 300 }), /Tale can be up to 256 MB/);
  assert.match(ivy.uploadProblem({ ...base, audience: "public" }), /rights/);
  assert.equal(ivy.formatForDuration(30), "short");
  assert.equal(ivy.formatForDuration(31), "medium");
  assert.equal(ivy.formatForDuration(300), "medium");
  assert.equal(ivy.formatForDuration(301), "long");
});

test("the upload body speaks the create road's shape", () => {
  const body = ivy.buildUploadBody({
    title: "  Hello ", description: "words", durationSeconds: 42,
    audience: "public", rightsAttested: true, fileName: "clip.mp4",
    fileBase64: "AAAA", width: 720, height: 1280,
    coverBase64: "BBBB", coverFileName: "cover.jpg",
  });
  assert.equal(body.title, "Hello");
  assert.equal(body.format, "medium");
  assert.equal(body.duration_seconds, 42);
  assert.equal(body.audience, "public");
  assert.equal(body.rights_attested, true);
  assert.equal(body.cover_base64, "BBBB");
  const bare = ivy.buildUploadBody({
    title: "T", description: "", durationSeconds: 5, audience: "private",
    rightsAttested: false, fileName: "a.mp4", fileBase64: "AA",
    width: 0, height: 0, coverBase64: null, coverFileName: null,
  });
  assert.equal("cover_base64" in bare, false);
  assert.equal(bare.format, "short");
});

test("comments and creator pages parse", () => {
  const comment = ivy.commentView({
    comment_id: "c1", video_id: "v1", parent_comment_id: null,
    body: "well climbed", author_identity: "bo.macksie.local",
    created_at_unix: 9, held: false, signature: "s",
  });
  assert.equal(comment.body, "well climbed");
  assert.equal(comment.parentCommentId, null);
  const creator = ivy.parseCreatorPage({
    creator: "ana.macksie.local", follower_count: 3,
    items: [clipJson("v1", 100)], next_cursor: null,
  });
  assert.equal(creator.followerCount, 3);
  assert.equal(creator.items.length, 1);
});
