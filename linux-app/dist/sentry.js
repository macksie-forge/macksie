"use strict";

/**
 * Sentry — the camera node's face, as plain logic (space 27).
 *
 * "Sentry keeps only clips of movement, and keeps them here, on this
 * computer. Nothing is watched until you turn a camera on."
 *
 * This file decides; app.js paints. The controller below takes its
 * network through two injected functions (`call` for JSON, `blob` for
 * pictures and clips), so the tests can run the SAME code the face runs
 * against a recording stub and prove the laws:
 *
 *   - an OFF camera is never asked for a picture or a piece of video;
 *   - adding a camera never turns it on, and the add flow ends on an
 *     Off tile;
 *   - removing a camera makes the member choose to keep or delete its
 *     clips — there is no silent default;
 *   - the "Watching" pip shows only while some camera is live;
 *   - nothing here names a web address that is not this computer's own
 *     Core: every road is a relative /api/v1/sentry path.
 */

/* Wrapped in a function: the desktop loads its scripts as plain browser
 * scripts sharing one global scope. Nothing leaks but window.SentryLib. */
(function () {
const SENTRY_SENTENCE = "Sentry keeps only clips of movement, and it keeps them here, on this computer. Nothing is watched until you turn a camera on.";
const SENTRY_PRIVACY_WORDS = "Only you can see your cameras — not your family, not your invite circle, not the web. Your pictures never leave your own network except to your own devices, through your own door.";
const SENTRY_ADD_OFF_WORDS = "Added. It is off — nothing is being watched. Turn it on when you want it watched.";
const SENTRY_NO_VIDEO_WORDS = "This computer's player could not play live video. The live picture keeps going.";
const SENTRY_AWAY_WORDS = "Away from home your footage passes through your door in transit but is never stored there.";

const SENTRY_ROADS = {
  cameras: "/api/v1/sentry/cameras",
  discover: "/api/v1/sentry/discover",
  test: "/api/v1/sentry/cameras/test",
  status: "/api/v1/sentry/status",
  archives: "/api/v1/sentry/archives",
};
const cam = (id) => `${SENTRY_ROADS.cameras}/${encodeURIComponent(id)}`;
const roadFor = {
  watch: (id) => `${cam(id)}/watch`,
  audio: (id) => `${cam(id)}/audio`,
  motion: (id) => `${cam(id)}/motion`,
  retention: (id) => `${cam(id)}/retention`,
  snapshot: (id) => `${cam(id)}/snapshot.jpg`,
  playlist: (id) => `${cam(id)}/live.m3u8`,
  clips: (id) => `${cam(id)}/clips`,
  clip: (id, ev) => `${cam(id)}/clips/${encodeURIComponent(ev)}`,
  poster: (id, ev) => `${cam(id)}/clips/${encodeURIComponent(ev)}/poster.jpg`,
  saveLast: (id) => `${cam(id)}/clips/save-last`,
  remove: (id) => cam(id),
  archive: (id) => `${SENTRY_ROADS.archives}/${encodeURIComponent(id)}`,
};

/** The word a tile wears. Words, not colour alone. */
function stateWords(camera) {
  if (!camera || !camera.watching) return "Off";
  switch (camera.state) {
    case "live": return "Live";
    case "connecting": return "Connecting…";
    case "unreachable": return "Can't reach it";
    default: return "Connecting…";
  }
}

/** Only a camera the member switched on AND that is showing a picture
 *  may be asked for pictures. Everything else: no request at all. */
function isLive(camera) {
  return !!camera && camera.watching === true && camera.state === "live";
}

function tileModel(camera) {
  return {
    id: camera.id,
    name: camera.name,
    word: stateWords(camera),
    on: camera.watching === true,
    wantsPicture: isLive(camera),
    problem: camera.watching && camera.state === "unreachable" ? (camera.problem || "The camera could not be reached.") : null,
    switchWords: camera.watching ? "Turn off" : "Turn on watching",
    recording: !!camera.recording,
  };
}

/** The "Watching" pip: visible only while some camera's ingest is running. */
function pipModel(status) {
  const n = status && Array.isArray(status.live) ? status.live.length : 0;
  if (n === 0) return { visible: false, text: "", href: "#/sentry" };
  return { visible: true, text: `● Watching: ${n} ${n === 1 ? "camera" : "cameras"}`, href: "#/sentry" };
}

function sizeWords(bytes) {
  const n = Number(bytes) || 0;
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)} MB`;
  return `${Math.max(1, Math.round(n / 1e3))} KB`;
}

function clipWords(clip) {
  const seconds = Math.max(0, (clip.ended_at || 0) - (clip.started_at || 0));
  const when = new Date((clip.started_at || 0) * 1000);
  const stamp = Number.isNaN(when.getTime()) ? "" : when.toLocaleString([], { dateStyle: "medium", timeStyle: "short" });
  const kind = clip.trigger === "manual" ? "Saved by you" : "Movement";
  const marks = [clip.pinned ? "★ Pinned" : "", clip.partial ? "Cut short when watching was turned off" : ""].filter(Boolean);
  return { title: `${kind} · ${stamp}`, meta: `${seconds}s · ${sizeWords(clip.size_bytes)}${marks.length ? " · " + marks.join(" · ") : ""}` };
}

const SENSITIVITY_WORDS = [
  [1, "1 — hardly anything sets it off"], [3, "3 — less touchy"], [5, "5 — the usual"], [7, "7 — more touchy"], [10, "10 — the slightest movement"],
];

const RETENTION_CHOICES = [
  { id: "forever", words: "Keep everything until I delete it (the usual)", body: {} },
  { id: "d7", words: "Delete clips older than 7 days", body: { age_days: 7 } },
  { id: "d30", words: "Delete clips older than 30 days", body: { age_days: 30 } },
  { id: "d90", words: "Delete clips older than 90 days", body: { age_days: 90 } },
];
const RETENTION_PINNED_WORDS = "Clips you pin with ★ are never deleted by a rule.";

function retentionChoiceFor(retention) {
  const days = retention && retention.age_days;
  const found = RETENTION_CHOICES.find((c) => (c.body.age_days || null) === (days || null));
  return found ? found.id : "forever";
}

/** The body for adding a camera. It carries NO watching field: adding
 *  never starts watching. Blank fields are left out. */
function addBody(form) {
  const body = { name: String((form && form.name) || "").trim() };
  const put = (key, value) => { const v = String(value == null ? "" : value).trim(); if (v) body[key] = v; };
  put("address", form && form.address);
  put("rtsp_url", form && form.rtsp_url);
  put("sub_url", form && form.sub_url);
  put("username", form && form.username);
  if (form && form.password) body.password = String(form.password);
  if (!body.name) return { error: "Give the camera a name — for example Hall." };
  if (!body.address && !body.rtsp_url) return { error: "Say where the camera is: pick one from the list, or type its address." };
  return { body };
}

function testBody(form) {
  const body = {};
  const put = (key, value) => { const v = String(value == null ? "" : value).trim(); if (v) body[key] = v; };
  put("address", form && form.address);
  put("rtsp_url", form && form.rtsp_url);
  put("sub_url", form && form.sub_url);
  put("username", form && form.username);
  if (form && form.password) body.password = String(form.password);
  if (!body.address && !body.rtsp_url) return { error: "Say where the camera is first." };
  return { body };
}

const REMOVE_QUESTION = "What should happen to this camera's saved clips?";
const REMOVE_CHOICES = [
  { id: "keep", words: "Keep its clips", detail: "They stay on this computer, in “Removed cameras”, and only you can open them." },
  { id: "delete", words: "Delete its clips too", detail: "Every clip and picture is erased from this computer, for good." },
];

function removeBody(choice) {
  if (choice !== "keep" && choice !== "delete") return { error: REMOVE_QUESTION };
  return { body: { keep_clips: choice === "keep" } };
}

/** HLS: the segment names a playlist lists (relative `live/seg-N.ts`). */
function playlistSegments(text) {
  return String(text || "").split("\n").map((l) => l.trim()).filter((l) => /^live\/seg-\d+\.ts$/.test(l));
}

/** Plain sentence from whatever went wrong. */
function cleanError(error) {
  const text = String(error && error.message ? error.message : error || "");
  if (/^Failed to fetch|NetworkError|Load failed/i.test(text)) return "Macksie's own program on this computer did not answer.";
  return text.replace(/^Error:\s*/, "") || "Something went wrong.";
}

/**
 * The controller. `deps`:
 *   call(method, path, body)  -> Promise<json>
 *   blob(path)                -> Promise<Blob-like>
 *   objectUrl(blob) / revoke(url)
 */
function createSentry(deps) {
  const { call, blob } = deps;
  const objectUrl = deps.objectUrl || ((b) => b);
  const revoke = deps.revoke || (() => {});
  const state = { cameras: [], status: { live: [], viewers: 0 }, pictures: {}, posters: {} };

  async function loadCameras() {
    const answer = await call("GET", SENTRY_ROADS.cameras, null);
    state.cameras = Array.isArray(answer.cameras) ? answer.cameras : [];
    return state.cameras;
  }
  async function loadStatus() {
    const answer = await call("GET", SENTRY_ROADS.status, null);
    state.status = { live: Array.isArray(answer.live) ? answer.live : [], viewers: answer.viewers || 0 };
    return pipModel(state.status);
  }
  /** Pictures for the cameras that are live — and ONLY those. `visible`
   *  false (the window or face is hidden) asks for nothing. */
  async function refreshPictures(visible) {
    if (visible === false) return [];
    const wanted = state.cameras.filter(isLive);
    // Forget pictures of cameras that are no longer live.
    for (const id of Object.keys(state.pictures)) {
      if (!wanted.some((c) => c.id === id)) { revoke(state.pictures[id]); delete state.pictures[id]; }
    }
    const got = [];
    await Promise.all(wanted.map(async (c) => {
      try {
        const b = await blob(roadFor.snapshot(c.id));
        if (state.pictures[c.id]) revoke(state.pictures[c.id]);
        state.pictures[c.id] = objectUrl(b);
        got.push(c.id);
      } catch (e) { /* a missed frame is not an error worth shouting */ }
    }));
    return got;
  }
  async function setWatching(id, on) {
    const answer = await call("POST", roadFor.watch(id), { on: !!on });
    if (!on) { revoke(state.pictures[id]); delete state.pictures[id]; }
    return answer.camera;
  }
  async function discover() {
    return call("POST", SENTRY_ROADS.discover, { listen_ms: 3000 });
  }
  async function testCamera(form) {
    const built = testBody(form);
    if (built.error) throw new Error(built.error);
    return call("POST", SENTRY_ROADS.test, built.body);
  }
  /** Add a camera. The answer MUST come back Off; the face never
   *  follows an add with a watch call. */
  async function addCamera(form) {
    const built = addBody(form);
    if (built.error) throw new Error(built.error);
    const answer = await call("POST", SENTRY_ROADS.cameras, built.body);
    if (answer.camera && answer.camera.watching) throw new Error("A new camera must start off.");
    return answer.camera;
  }
  async function removeCamera(id, choice) {
    const built = removeBody(choice);
    if (built.error) throw new Error(built.error);
    revoke(state.pictures[id]); delete state.pictures[id];
    return call("DELETE", roadFor.remove(id), built.body);
  }
  async function loadClips(id) { return call("GET", roadFor.clips(id), null); }
  async function markClip(id, ev, change) { return call("PATCH", roadFor.clip(id, ev), change); }
  async function deleteClip(id, ev) { return call("DELETE", roadFor.clip(id, ev), null); }
  async function saveLast(id) { return call("POST", roadFor.saveLast(id), {}); }
  async function setAudio(id, on) { return call("POST", roadFor.audio(id), { on: !!on }); }
  async function setMotion(id, sensitivity, mask) { return call("POST", roadFor.motion(id), { sensitivity: Number(sensitivity), mask: mask || [] }); }
  async function setRetention(id, choiceId) {
    const choice = RETENTION_CHOICES.find((c) => c.id === choiceId) || RETENTION_CHOICES[0];
    return call("POST", roadFor.retention(id), choice.body);
  }
  /** Live video: the newest few pieces from the playlist, as one blob,
   *  only for a live camera. */
  async function liveVideo(camera) {
    if (!isLive(camera)) return null;
    const list = await blob(roadFor.playlist(camera.id));
    const text = typeof list.text === "function" ? await list.text() : String(list);
    const names = playlistSegments(text).slice(-3);
    const parts = [];
    for (const name of names) parts.push(await blob(`${cam(camera.id)}/${name}`));
    return parts;
  }
  return {
    state, loadCameras, loadStatus, refreshPictures, setWatching, discover, testCamera, addCamera,
    removeCamera, loadClips, markClip, deleteClip, saveLast, setAudio, setMotion, setRetention, liveVideo,
  };
}

const SentryLib = {
  SENTRY_SENTENCE, SENTRY_PRIVACY_WORDS, SENTRY_ADD_OFF_WORDS, SENTRY_NO_VIDEO_WORDS, SENTRY_AWAY_WORDS,
  SENTRY_ROADS, roadFor, REMOVE_QUESTION, REMOVE_CHOICES, RETENTION_CHOICES, RETENTION_PINNED_WORDS, SENSITIVITY_WORDS,
  stateWords, isLive, tileModel, pipModel, sizeWords, clipWords, retentionChoiceFor, addBody, testBody, removeBody,
  playlistSegments, cleanError, createSentry,
};

  if (typeof window !== "undefined") window.SentryLib = SentryLib;
  if (typeof module !== "undefined" && module.exports) module.exports = SentryLib;
})();
