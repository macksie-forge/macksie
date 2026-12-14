"use strict";
const assert = require("node:assert/strict");
const { test } = require("node:test");
const fs = require("node:fs");
const path = require("node:path");

const S = require("../dist/sentry.js");
const Faces = require("../dist/faces.js");
const read = (rel) => fs.readFileSync(path.join(__dirname, rel), "utf8");
const app = read("../dist/app.js");
const html = read("../dist/index.html");
const css = read("../dist/beauty.css");
const sentryJs = read("../dist/sentry.js");
const faceSource = app.slice(app.indexOf("/* SENTRY-FACE-BEGIN */"), app.indexOf("/* SENTRY-FACE-END */"));

const CAMERAS = [
  { id: "cam-off", name: "Off one", watching: false, state: "off" },
  { id: "cam-live", name: "Live one", watching: true, state: "live", recording: true },
  { id: "cam-wait", name: "Waiting", watching: true, state: "connecting" },
  { id: "cam-lost", name: "Lost", watching: true, state: "unreachable", problem: "The camera could not be reached on the network." },
];

/** A recording stub for the network: every request the face would make. */
function stubNet(cameras = CAMERAS, extra = {}) {
  const requests = [];
  const call = async (method, p, body) => {
    requests.push({ kind: "call", method, path: p, body });
    if (extra.call) { const out = extra.call(method, p, body); if (out !== undefined) return out; }
    if (p === "/api/v1/sentry/cameras" && method === "GET") return { cameras };
    if (p === "/api/v1/sentry/status") return { live: cameras.filter((c) => c.watching).map((c) => ({ camera_id: c.id, name: c.name })), viewers: 0 };
    if (p === "/api/v1/sentry/cameras" && method === "POST") return { camera: { id: "cam-new", name: body.name, watching: false, state: "off" } };
    return {};
  };
  const revoked = [];
  const blob = async (p) => {
    requests.push({ kind: "blob", path: p });
    return p.endsWith(".m3u8") ? { text: async () => "#EXTM3U\nlive/seg-4.ts\nlive/seg-5.ts\nlive/seg-6.ts\nlive/seg-7.ts\n" } : { bytes: 1, path: p };
  };
  const sentry = S.createSentry({ call, blob, objectUrl: (b) => `blob:${b.path}`, revoke: (u) => revoked.push(u) });
  return { sentry, requests, revoked };
}

test("the top of Sentry carries the one plain sentence, and space 27 is a door to it", () => {
  assert.equal(S.SENTRY_SENTENCE, "Sentry keeps only clips of movement, and it keeps them here, on this computer. Nothing is watched until you turn a camera on.");
  assert.ok(faceSource.includes("SENTRY_SENTENCE"));
  const space = Faces.spaceByNumber(27);
  assert.equal(space.name, "Sentry");
  assert.equal(space.route, "#/sentry");
  assert.ok(space.face);
  assert.ok(app.includes('route === "sentry/add" || route === "sentry/removed" || route.startsWith("sentry/")'), "the router carries the face");
  assert.equal(Faces.SPACES.length, 33, "the canonical 33 are untouched");
});

test("an OFF tile makes NO snapshot or segment request — only live cameras are asked for pictures", async () => {
  const { sentry, requests } = stubNet();
  await sentry.loadCameras();
  requests.length = 0;
  const got = await sentry.refreshPictures(true);
  assert.deepEqual(got, ["cam-live"]);
  const pictureAsks = requests.filter((r) => r.kind === "blob").map((r) => r.path);
  assert.deepEqual(pictureAsks, ["/api/v1/sentry/cameras/cam-live/snapshot.jpg"]);
  for (const id of ["cam-off", "cam-wait", "cam-lost"]) {
    assert.ok(!requests.some((r) => r.path.includes(id)), `${id} was never asked for anything`);
  }
  // A hidden window asks for nothing at all.
  requests.length = 0;
  assert.deepEqual(await sentry.refreshPictures(false), []);
  assert.equal(requests.length, 0);
  // All-off: zero requests.
  const quiet = stubNet([CAMERAS[0]]);
  await quiet.sentry.loadCameras();
  quiet.requests.length = 0;
  await quiet.sentry.refreshPictures(true);
  assert.equal(quiet.requests.length, 0, "an all-off bench asks the Core for no pictures");
  // Live video is refused for an off camera before any request leaves.
  assert.equal(await quiet.sentry.liveVideo(CAMERAS[0]), null);
  assert.equal(quiet.requests.length, 0);
});

test("turning a camera off lets go of its picture at once", async () => {
  const { sentry, revoked } = stubNet();
  await sentry.loadCameras();
  await sentry.refreshPictures(true);
  assert.ok(sentry.state.pictures["cam-live"]);
  await sentry.setWatching("cam-live", false);
  assert.equal(sentry.state.pictures["cam-live"], undefined);
  assert.ok(revoked.includes("blob:/api/v1/sentry/cameras/cam-live/snapshot.jpg"));
});

test("live video fetches the newest pieces of a live camera's playlist, and only those", async () => {
  const { sentry, requests } = stubNet();
  await sentry.loadCameras();
  requests.length = 0;
  const parts = await sentry.liveVideo(CAMERAS[1]);
  assert.equal(parts.length, 3);
  assert.deepEqual(requests.map((r) => r.path), [
    "/api/v1/sentry/cameras/cam-live/live.m3u8",
    "/api/v1/sentry/cameras/cam-live/live/seg-5.ts",
    "/api/v1/sentry/cameras/cam-live/live/seg-6.ts",
    "/api/v1/sentry/cameras/cam-live/live/seg-7.ts",
  ].slice(0, 1).concat([
    "/api/v1/sentry/cameras/cam-live/live/seg-5.ts",
    "/api/v1/sentry/cameras/cam-live/live/seg-6.ts",
    "/api/v1/sentry/cameras/cam-live/live/seg-7.ts",
  ]));
  assert.deepEqual(S.playlistSegments("#EXTM3U\n../etc/passwd\nlive/seg-1.ts\nhttp://evil/x.ts\nlive/seg-2.ts"), ["live/seg-1.ts", "live/seg-2.ts"]);
});

test("the tile says Off / Live / Connecting / Can't reach it in words, and only a live one wants a picture", () => {
  const words = CAMERAS.map((c) => S.tileModel(c));
  assert.deepEqual(words.map((t) => t.word), ["Off", "Live", "Connecting…", "Can't reach it"]);
  assert.deepEqual(words.map((t) => t.wantsPicture), [false, true, false, false]);
  assert.equal(words[0].switchWords, "Turn on watching");
  assert.equal(words[1].switchWords, "Turn off");
  assert.equal(words[3].problem, "The camera could not be reached on the network.");
  // A hand-edited answer that says "live" for an off camera still shows Off and asks for nothing.
  assert.equal(S.tileModel({ id: "x", name: "x", watching: false, state: "live" }).wantsPicture, false);
  assert.equal(S.stateWords({ watching: false, state: "live" }), "Off");
});

test("the Watching pip shows only while a camera is live, and it counts in words", async () => {
  assert.deepEqual(S.pipModel({ live: [] }), { visible: false, text: "", href: "#/sentry" });
  assert.deepEqual(S.pipModel(null), { visible: false, text: "", href: "#/sentry" });
  assert.equal(S.pipModel({ live: [{}] }).text, "● Watching: 1 camera");
  assert.equal(S.pipModel({ live: [{}, {}] }).text, "● Watching: 2 cameras");
  const watching = stubNet();
  assert.equal((await watching.sentry.loadStatus()).visible, true);
  const dark = stubNet([CAMERAS[0]]);
  assert.equal((await dark.sentry.loadStatus()).visible, false, "all cameras off: no pip");
});

test("the pip stands outside every face: in the page chrome, polled from boot on every route", () => {
  const pipAt = html.indexOf('id="sentry-pip"');
  const mainAt = html.indexOf('<main id="page"');
  const mainEnd = html.indexOf("</main>");
  assert.ok(pipAt > mainEnd && mainAt > 0, "the pip is a sibling of the page, so no face can repaint it away");
  assert.match(html, /id="sentry-pip"[^>]*hidden/, "hidden until a camera is being watched");
  const boot = app.slice(app.indexOf("refreshAll();\nsetInterval(refreshAll, 10000);"));
  assert.ok(boot.includes("sentryPipTick();") && boot.includes("setInterval(sentryPipTick"), "polled from boot, not from the Sentry face");
  assert.ok(!/route\s*===\s*"sentry"/.test(app.slice(app.indexOf("async function sentryPipTick"), app.indexOf("function sentryLeave"))), "the pip does not depend on the route");
  assert.ok(css.includes(".sentry-pip { position: fixed"));
});

test("the add flow starts OFF: it never sends a watching flag and never follows an add with a watch call", async () => {
  const built = S.addBody({ name: " Hall ", address: "192.168.1.60", username: "admin", password: "pw", rtsp_url: "", sub_url: "" });
  assert.deepEqual(built.body, { name: "Hall", address: "192.168.1.60", username: "admin", password: "pw" });
  assert.ok(!("watching" in built.body) && !("on" in built.body));
  const { sentry, requests } = stubNet([]);
  const camera = await sentry.addCamera({ name: "Hall", address: "192.168.1.60" });
  assert.equal(camera.watching, false);
  assert.equal(requests.length, 1, "exactly one request: the add");
  assert.deepEqual([requests[0].method, requests[0].path], ["POST", "/api/v1/sentry/cameras"]);
  assert.ok(!requests.some((r) => /\/watch$/.test(r.path)), "no watch call after an add");
  // A Core that answered "watching" would be refused by the face, not painted.
  const bad = stubNet([], { call: (m, p) => (m === "POST" && p === "/api/v1/sentry/cameras" ? { camera: { id: "x", name: "x", watching: true } } : undefined) });
  await assert.rejects(() => bad.sentry.addCamera({ name: "x", address: "10.0.0.2" }), /must start off/);
  // Words for missing pieces; nothing sent.
  assert.match(S.addBody({ name: "", address: "x" }).error, /name/);
  assert.match(S.addBody({ name: "Hall" }).error, /where the camera is/);
  const empty = stubNet([]);
  await assert.rejects(() => empty.sentry.addCamera({ name: "" }));
  assert.equal(empty.requests.length, 0);
  assert.equal(S.SENTRY_ADD_OFF_WORDS.startsWith("Added. It is off"), true);
  // The face ends the flow on the grid (an Off tile) with those words.
  assert.ok(faceSource.includes("S.SENTRY_ADD_OFF_WORDS") && faceSource.includes('window.location.hash = "#/sentry"; // ends on an OFF tile'));
  assert.ok(!/addCamera\([\s\S]{0,400}setWatching/.test(faceSource), "the add handler never turns anything on");
});

test("remove asks keep or delete — there is no silent default", async () => {
  assert.equal(S.REMOVE_CHOICES.length, 2);
  assert.deepEqual(S.REMOVE_CHOICES.map((c) => c.words), ["Keep its clips", "Delete its clips too"]);
  assert.match(S.removeBody(undefined).error, /saved clips/);
  assert.match(S.removeBody("").error, /saved clips/);
  assert.deepEqual(S.removeBody("keep").body, { keep_clips: true });
  assert.deepEqual(S.removeBody("delete").body, { keep_clips: false });
  const { sentry, requests } = stubNet();
  await assert.rejects(() => sentry.removeCamera("cam-off"), /saved clips/);
  assert.equal(requests.length, 0, "no request leaves until the member has chosen");
  await sentry.removeCamera("cam-off", "delete");
  assert.deepEqual(requests.at(-1), { kind: "call", method: "DELETE", path: "/api/v1/sentry/cameras/cam-off", body: { keep_clips: false } });
  await sentry.removeCamera("cam-off", "keep");
  assert.equal(requests.at(-1).body.keep_clips, true);
  // The dialog paints both buttons, a cancel, and wires the click to the chosen word only.
  assert.ok(faceSource.includes("data-sentry-remove-choice") && faceSource.includes("sentry-remove-cancel"));
  assert.ok(faceSource.includes('getAttribute("data-sentry-remove-choice")'));
  assert.ok(!/removeCamera\([^)]*,\s*"(keep|delete)"\)/.test(faceSource), "the face never hard-codes the answer");
});

test("clips: words, sizes, pin and the rule that never touches a pin", () => {
  const w = S.clipWords({ started_at: 1_800_000_000, ended_at: 1_800_000_030, trigger: "motion", size_bytes: 24_000_000, pinned: true, partial: true });
  assert.match(w.title, /^Movement · /);
  assert.equal(w.meta.split(" · ")[0], "30s");
  assert.ok(w.meta.includes("24.0 MB") && w.meta.includes("★ Pinned") && w.meta.includes("Cut short when watching was turned off"));
  assert.match(S.clipWords({ trigger: "manual" }).title, /^Saved by you/);
  assert.equal(S.sizeWords(500), "1 KB");
  assert.equal(S.sizeWords(2_500_000_000), "2.5 GB");
  assert.equal(S.RETENTION_CHOICES[0].id, "forever", "the first and default choice keeps everything");
  assert.deepEqual(S.RETENTION_CHOICES[0].body, {});
  assert.equal(S.retentionChoiceFor({ age_days: null }), "forever");
  assert.equal(S.retentionChoiceFor({ age_days: 30 }), "d30");
  assert.match(S.RETENTION_PINNED_WORDS, /never deleted/);
});

test("settings and clip actions ride the right roads", async () => {
  const { sentry, requests } = stubNet();
  await sentry.setAudio("cam-1", true);
  await sentry.setMotion("cam-1", "7", []);
  await sentry.setRetention("cam-1", "d30");
  await sentry.setRetention("cam-1", "nonsense");
  await sentry.markClip("cam-1", "ev-1", { pinned: true });
  await sentry.deleteClip("cam-1", "ev-1");
  await sentry.saveLast("cam-1");
  assert.deepEqual(requests.map((r) => [r.method, r.path, r.body]), [
    ["POST", "/api/v1/sentry/cameras/cam-1/audio", { on: true }],
    ["POST", "/api/v1/sentry/cameras/cam-1/motion", { sensitivity: 7, mask: [] }],
    ["POST", "/api/v1/sentry/cameras/cam-1/retention", { age_days: 30 }],
    ["POST", "/api/v1/sentry/cameras/cam-1/retention", {}],
    ["PATCH", "/api/v1/sentry/cameras/cam-1/clips/ev-1", { pinned: true }],
    ["DELETE", "/api/v1/sentry/cameras/cam-1/clips/ev-1", null],
    ["POST", "/api/v1/sentry/cameras/cam-1/clips/save-last", {}],
  ]);
  assert.match(sentryJs, /encodeURIComponent\(ev\)/, "ids are encoded into the path");
});

test("there are NO external origins in the face: every road is a relative /api/v1/sentry path on the Core", () => {
  for (const [name, text] of [["sentry.js", sentryJs], ["the Sentry face in app.js", faceSource]]) {
    const urls = text.match(/https?:\/\/[^\s"'`)]*/g) || [];
    assert.deepEqual(urls, [], `${name} names an outside address: ${urls}`);
    assert.ok(!/\/\/cdn\.|googleapis|gstatic|unpkg|jsdelivr|cloudflare/i.test(text), `${name} reaches for a CDN`);
  }
  for (const road of Object.values(S.SENTRY_ROADS)) assert.ok(road.startsWith("/api/v1/sentry/"));
  for (const make of Object.values(S.roadFor)) assert.ok(make("cam-x", "ev-x").startsWith("/api/v1/sentry/"));
  // Every fetch in the face goes through the Core's own base.
  const fetches = faceSource.match(/fetch\([^)]*\)/g) || [];
  assert.ok(fetches.length > 0 && fetches.every((f) => f.includes("CORE_BASE")), `fetches: ${fetches}`);
  // No third-party script or stylesheet was added to the page for Sentry.
  assert.ok(!/<script[^>]+src="https?:/.test(html) && !/<link[^>]+href="https?:/.test(html));
  // No analytics of footage: the face never posts a picture anywhere.
  assert.ok(!/navigator\.sendBeacon|XMLHttpRequest|WebSocket|EventSource/.test(faceSource));
});

test("no thumbnails or camera data on any public surface: the Wall kit and the butterfly tile show words only", () => {
  const space = Faces.spaceByNumber(27);
  assert.ok(!/snapshot|jpg|blob:/i.test(`${space.line} ${space.face}`));
  const kit = fs.readFileSync(path.join(__dirname, "../../kits/sentry/kit.json"), "utf8");
  assert.ok(!/snapshot|live|rtsp|camera_id/i.test(kit.replace(/"description"[^\n]*/g, "")), "the Sentry kit tile carries no live data");
});

test("purple law: Sentry's colours are the #5E2B97 family, lavenders and black/white — zero teal, no brass", () => {
  const block = css.slice(css.indexOf("/* ---- Sentry (space 27)"), css.indexOf("/* ---------- Proof (space 35)"));
  const hexes = [...new Set(block.match(/#[0-9A-Fa-f]{6}\b/g) || [])];
  assert.ok(hexes.length > 5);
  for (const hex of hexes) {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
    const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min;
    if (d < 0.08) continue; // neutral: black / white / gray
    let h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
    h = (h * 60 + 360) % 360;
    assert.ok(h >= 255 && h <= 295, `${hex} (hue ${Math.round(h)}) is not purple/lavender`);
  }
  assert.ok(!/teal|cyan|gold|brass|#B8860B|#C9A227/i.test(block));
  assert.ok(block.includes("#5E2B97"));
});

test("sentry.js shares the page with the other scripts without a clash (browser-style load)", () => {
  const vm = require("node:vm");
  const ctx = vm.createContext({ window: {}, console });
  for (const file of ["tally.js", "proof.js", "sentry.js"]) vm.runInContext(read(`../dist/${file}`), ctx, { filename: file });
  assert.equal(ctx.window.SentryLib.SENTRY_SENTENCE, S.SENTRY_SENTENCE);
  assert.ok(ctx.window.ProofLib && ctx.window.TallyLib);
  assert.ok(html.indexOf('src="proof.js"') < html.indexOf('src="sentry.js"') && html.indexOf('src="sentry.js"') < html.indexOf('src="app.js"'));
});

test("every control speaks plain words", () => {
  for (const words of ["Add a camera", "Find cameras on my network", "Test it — show me what it sees", "Add this camera (it will be off)", "Save the last 30 seconds", "Watch live video", "Remove this camera…", "Cancel — keep the camera", "Removed cameras"]) {
    assert.ok(faceSource.includes(words), `the face says “${words}”`);
  }
  assert.ok(S.SENTRY_PRIVACY_WORDS.includes("Only you can see your cameras"));
  assert.equal(S.cleanError(new Error("Failed to fetch")), "Macksie's own program on this computer did not answer.");
  assert.equal(S.cleanError(new Error("Error: Boom")), "Boom");
});
