"use strict";
/*
 * Ivy — the pure logic of the desktop feed (Run #3, Lane 1b).
 *
 * The Core's Ivy commons roads (core/src/routes/ivy.rs) serve two
 * feeds only — Following and Latest, newest first, cursor
 * paginated, no ranking of any kind — plus comments, follows,
 * creator pages, and a like that is a 👍 Rise through the Ten
 * Marks (no separate like counter: a clip carries the whole
 * MarkCounts and the Rise count is the one the button speaks).
 * Everything here is plain data work — parsing, paging, follow
 * state, Rise toggling, preload windows, upload shaping — so it
 * can be pinned by node --test without a Core or a browser. The
 * Android face carries the same logic in IvyModels.kt; the words,
 * the order, and the rules are the same on both.
 */

/* The two feeds, in the order the switcher speaks them. */
const FEEDS = [
  { key: "following", label: "Following", path: "/ivy/feed/following" },
  { key: "latest", label: "Latest", path: "/ivy/feed/latest" },
];

function feedByKey(key) {
  return FEEDS.find((feed) => feed.key === key) || FEEDS[0];
}

/* One clip as a feed speaks of it: the signed video record, flat,
 * plus mark_counts and comment_count (the Core's FeedClip). */
function clipView(raw) {
  if (!raw || typeof raw !== "object") return null;
  const counts = raw.mark_counts || {};
  const title = raw.title || "";
  const description = raw.description || "";
  return {
    videoId: raw.video_id || "",
    title,
    description,
    caption: description ? `${title} · ${description}` : title,
    format: raw.format || "",
    durationSeconds: raw.duration_seconds || 0,
    creator: raw.author_identity || "",
    createdAtUnix: raw.created_at_unix || 0,
    width: raw.width || 0,
    height: raw.height || 0,
    hasCover: Boolean(raw.cover_file_name),
    rise: counts.rise || 0,
    markCounts: {
      rise: counts.rise || 0,
      sink: counts.sink || 0,
      witness: counts.witness || 0,
      protect: counts.protect || 0,
      flag: counts.flag || 0,
      dispute: counts.dispute || 0,
      appeal: counts.appeal || 0,
      validate: counts.validate || 0,
      quarantine: counts.quarantine || 0,
      redeem: counts.redeem || 0,
    },
    commentCount: raw.comment_count || 0,
  };
}

function parseFeedPage(json) {
  const items = (json && Array.isArray(json.items) ? json.items : [])
    .map(clipView)
    .filter(Boolean);
  return { items, nextCursor: (json && json.next_cursor) || null };
}

function parseCreatorPage(json) {
  const page = parseFeedPage(json);
  return {
    creator: (json && json.creator) || "",
    followerCount: (json && json.follower_count) || 0,
    items: page.items,
    nextCursor: page.nextCursor,
  };
}

function commentView(raw) {
  if (!raw || typeof raw !== "object") return null;
  return {
    commentId: raw.comment_id || "",
    videoId: raw.video_id || "",
    parentCommentId: raw.parent_comment_id || null,
    body: raw.body || "",
    creator: raw.author_identity || "",
    createdAtUnix: raw.created_at_unix || 0,
    held: Boolean(raw.held),
  };
}

/* Cursors, in the Core's own shape: "{created_at}:{video_id}". */
function parseCursor(cursor) {
  if (!cursor || typeof cursor !== "string") return null;
  const colon = cursor.indexOf(":");
  if (colon <= 0 || colon === cursor.length - 1) return null;
  const at = Number(cursor.slice(0, colon));
  if (!Number.isFinite(at)) return null;
  return { createdAt: at, videoId: cursor.slice(colon + 1) };
}

function isValidCursor(cursor) {
  return parseCursor(cursor) !== null;
}

/*
 * Lay a page down on the feed in hand: clips append in the Core's
 * order, a clip never stands twice, and a next cursor that merely
 * repeats the cursor just spent ends the road instead of looping.
 * Mutates and returns `feed` ({items, nextCursor}).
 */
function appendPage(feed, page, usedCursor) {
  const seen = new Set(feed.items.map((clip) => clip.videoId));
  let fresh = 0;
  for (const clip of page.items) {
    if (seen.has(clip.videoId)) continue;
    seen.add(clip.videoId);
    feed.items.push(clip);
    fresh += 1;
  }
  feed.nextCursor = page.nextCursor && page.nextCursor !== usedCursor
    ? page.nextCursor
    : null;
  return fresh;
}

function shouldLoadMore(feed, currentIndex, threshold = 2) {
  return Boolean(
    feed && feed.nextCursor && feed.items.length > 0 &&
    currentIndex >= feed.items.length - 1 - threshold,
  );
}

/* Round 5: may the feed start its own load right now? Never while one is
 * running, never once loaded, and never while a failure stands: the failed
 * load's repaint used to restart it, forever (thousands of requests). After
 * an error only the member's Retry begins another load. */
function shouldAutoLoadFeed(state) {
  return Boolean(state) && !state.feedLoaded && !state.feedLoading && !state.feedError;
}

/* The optimistic Rise toggle: the count moves by one in the
 * direction the toggle will land. `risen` is a Set of video ids. */
function optimisticRise(feed, risen, videoId) {
  const clip = feed.items.find((item) => item.videoId === videoId);
  if (!clip) return null;
  const nowRisen = !risen.has(videoId);
  if (nowRisen) risen.add(videoId); else risen.delete(videoId);
  clip.rise = Math.max(0, clip.rise + (nowRisen ? 1 : -1));
  clip.markCounts.rise = clip.rise;
  return clip;
}

/* The Core's word after a Rise toggle settles the counts whole. */
function applyLikeResult(feed, risen, videoId, result) {
  const clip = feed.items.find((item) => item.videoId === videoId);
  if (!clip || !result) return null;
  const counts = result.counts || {};
  clip.markCounts = {
    rise: counts.rise || 0,
    sink: counts.sink || 0,
    witness: counts.witness || 0,
    protect: counts.protect || 0,
    flag: counts.flag || 0,
    dispute: counts.dispute || 0,
    appeal: counts.appeal || 0,
    validate: counts.validate || 0,
    quarantine: counts.quarantine || 0,
    redeem: counts.redeem || 0,
  };
  clip.rise = clip.markCounts.rise;
  const marks = Array.isArray(result.viewer_marks) ? result.viewer_marks : [];
  if (marks.includes("rise")) risen.add(videoId); else risen.delete(videoId);
  return clip;
}

function noteCommentPosted(feed, videoId) {
  const clip = feed.items.find((item) => item.videoId === videoId);
  if (clip) clip.commentCount += 1;
  return clip || null;
}

/* Follow state: the creators this member follows, as the Core lists them. */
function parseFollows(json) {
  const list = json && Array.isArray(json.follows) ? json.follows : [];
  return list.filter((name) => typeof name === "string" && name.length > 0);
}

function isFollowing(follows, creator) {
  return follows.includes(creator);
}

/* The Core refuses a self-follow; the client says so first, plainly. */
function followProblem(follows, creator, ownName) {
  if (!creator) return "No creator was named.";
  if (ownName && creator === ownName) return "You cannot follow yourself.";
  return null; // already following is fine: the Core's follow is idempotent
}

/*
 * The preload plan: the clip that plays, the one queued behind it,
 * and the one whose head the Range prefetch warms. One clip ahead —
 * the next one only, never a speculative binge.
 */
const HEAD_BYTES = 256 * 1024;
const RANGE_HEADER = `bytes=0-${HEAD_BYTES - 1}`;

function preloadWindow(items, index) {
  if (!Array.isArray(items) || index < 0 || index >= items.length) return [];
  return [items[index], items[index + 1]].filter(Boolean);
}

function prefetchTarget(items, index) {
  if (!Array.isArray(items) || index < 0 || index >= items.length) return null;
  return items[index + 1] || null;
}

function streamPath(videoId) {
  return `/ivy/videos/${encodeURIComponent(videoId)}/stream`;
}

/* The feed's <video> elements cannot send the auth header, so the
 * feed plays through the public stream road (feed clips are public). */
function publicStreamPath(videoId) {
  return `/ivy/public/videos/${encodeURIComponent(videoId)}/stream`;
}

function coverPath(videoId) {
  return `/ivy/videos/${encodeURIComponent(videoId)}/cover`;
}

function captionsPath(videoId) {
  return `/ivy/videos/${encodeURIComponent(videoId)}/captions`;
}

/* Upload shaping, mirroring the Core's own refusals: each kind of
 * clip has its own file cap (a Glimpse 64 MB, a Tale 256 MB, a Saga
 * 2 GB) and a Saga runs up to 4 hours, so a feature film fits. */
const MAX_BYTES_BY_FORMAT = { short: 64 * 1024 * 1024, medium: 256 * 1024 * 1024, long: 2 * 1024 * 1024 * 1024 };
const MAX_VIDEO_BYTES = MAX_BYTES_BY_FORMAT.long;
const MAX_SECONDS = 4 * 60 * 60;
const FORMAT_NAME = { short: "Glimpse", medium: "Tale", long: "Saga" };

function formatForDuration(durationSeconds) {
  if (durationSeconds <= 30) return "short";
  if (durationSeconds <= 300) return "medium";
  return "long";
}

function capWords(bytes) {
  const gib = 1024 * 1024 * 1024;
  return bytes >= gib && bytes % gib === 0 ? `${bytes / gib} GB` : `${Math.round(bytes / (1024 * 1024))} MB`;
}

function extensionOf(fileName) {
  const dot = String(fileName || "").lastIndexOf(".");
  return dot < 0 ? "" : String(fileName).slice(dot + 1).toLowerCase();
}

function uploadProblem({ title, fileName, fileBytes, durationSeconds, audience, rightsAttested }) {
  if (!title || !String(title).trim()) return "Give the clip a title. Its caption starts there.";
  if (!fileBytes || fileBytes <= 0) return "That video could not be read.";
  if (fileBytes > MAX_VIDEO_BYTES) return "Video exceeds the 2 GB upload limit.";
  if (!durationSeconds || durationSeconds <= 0) return "Duration must be a positive number of seconds.";
  if (durationSeconds > MAX_SECONDS) return "A clip can be up to 4 hours long.";
  const format = formatForDuration(durationSeconds);
  if (fileBytes > MAX_BYTES_BY_FORMAT[format]) {
    return `A ${FORMAT_NAME[format]} can be up to ${capWords(MAX_BYTES_BY_FORMAT[format])}.`;
  }
  if (!["mp4", "webm", "ogv", "ogg"].includes(extensionOf(fileName))) {
    return "Ivy takes MP4, WebM, or Ogg video.";
  }
  if (audience === "public" && !rightsAttested) {
    return "Confirm that you have the rights or permission to share a public video.";
  }
  return null;
}

function buildUploadBody({ title, description, durationSeconds, audience, rightsAttested, fileName, fileBase64, width, height, coverBase64, coverFileName }) {
  const body = {
    title: String(title || "").trim(),
    description: String(description || "").trim(),
    format: formatForDuration(durationSeconds),
    duration_seconds: durationSeconds,
    audience: audience || "private",
    rights_attested: Boolean(rightsAttested),
    adult_content: false,
    file_name: fileName,
    file_base64: fileBase64,
    width: width || 0,
    height: height || 0,
  };
  if (coverBase64 && coverFileName) {
    body.cover_base64 = coverBase64;
    body.cover_file_name = coverFileName;
  }
  return body;
}

const IVY_API = {
  FEEDS, feedByKey, clipView, parseFeedPage, parseCreatorPage, commentView,
  parseCursor, isValidCursor, appendPage, shouldLoadMore, shouldAutoLoadFeed,
  optimisticRise, applyLikeResult, noteCommentPosted,
  parseFollows, isFollowing, followProblem,
  HEAD_BYTES, RANGE_HEADER, preloadWindow, prefetchTarget, streamPath, publicStreamPath, coverPath, captionsPath,
  MAX_VIDEO_BYTES, MAX_BYTES_BY_FORMAT, MAX_SECONDS, formatForDuration, extensionOf, uploadProblem, buildUploadBody,
};

if (typeof window !== "undefined") {
  window.MacksieIvy = IVY_API;
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = IVY_API;
}
