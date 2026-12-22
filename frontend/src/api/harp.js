/* Harp: the pure logic and the Core roads of the music and podcast room.
 *
 * Every road named here already stands in the Core:
 *   core/src/routes/harp.rs       tracks, queue, Podcast Index search and
 *                                 episodes, saved shows, playback (resume),
 *                                 episode queue, downloads, the member's
 *                                 own shows and their feed
 *   core/src/routes/playlists.rs  the member's playlists (/harp/lists)
 *   core/src/routes/library.rs    the music folder on this computer
 *   /api/v1/lives                 live shows (app "harp")
 * Nothing here invents a road, and nothing here holds made-up rows: an
 * empty answer is shown as empty. Plain JS (no JSX) so node --test can
 * import it. */
import { coreBlobRequest, coreRequest } from "./coreClient.js";

const post = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
const put = (body) => ({ method: "PUT", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
const q = encodeURIComponent;

/* ---------------- the roads ---------------- */

export const harpRoads = {
  // Podcasts (Podcast Index through this Core's own credentials).
  search: (term) => coreRequest(`/api/v1/harp/discover?q=${q(String(term || "").trim())}`),
  episodes: (feedId) => coreRequest(`/api/v1/harp/episodes?feed_id=${q(feedId)}`),
  savedShows: () => coreRequest("/api/v1/harp/saved-shows"),
  saveShow: (feed) => coreRequest("/api/v1/harp/saved-shows", post(saveShowBody(feed))),
  unsaveShow: (feedId) => coreRequest(`/api/v1/harp/saved-shows?feed_id=${q(feedId)}`, { method: "DELETE" }),
  // Where you left off: one record per thing played, music or episode.
  playback: () => coreRequest("/api/v1/harp/playback"),
  playbackFor: (key) => coreRequest(`/api/v1/harp/playback?key=${q(key)}`),
  setPlayback: (record) => coreRequest("/api/v1/harp/playback", post(record)),
  episodeQueue: () => coreRequest("/api/v1/harp/episode-queue"),
  setEpisodeQueue: (keys) => coreRequest("/api/v1/harp/episode-queue", post({ episode_keys: keys })),
  // Saving episodes onto this Core (the daily pacing cap applies).
  downloads: () => coreRequest("/api/v1/harp/downloads"),
  startDownload: (key, episode) => coreRequest("/api/v1/harp/downloads", post({ episode_key: key, title: episode.title, enclosure_url: episode.audio })),
  downloadAudio: (downloadId) => coreBlobRequest(`/api/v1/harp/downloads/${q(downloadId)}/content`),
  // Music: the music folder, signed Harp tracks, the music queue, playlists.
  music: (folder) => coreRequest(`/api/v1/library/music?folder=${q(folder || "")}`),
  musicAudio: (path) => coreBlobRequest(`/api/v1/library/bytes?shelf=music&path=${q(path)}`),
  vaultAudio: (fileId) => coreBlobRequest(`/api/v1/files/${q(fileId)}/content`),
  files: () => coreRequest("/api/v1/files"),
  tracks: () => coreRequest("/api/v1/harp/tracks"),
  createTrack: (body) => coreRequest("/api/v1/harp/tracks", post(body)),
  deleteTrack: (trackId) => coreRequest(`/api/v1/harp/tracks/${q(trackId)}`, { method: "DELETE" }),
  queue: () => coreRequest("/api/v1/harp/queue"),
  enqueue: (trackId) => coreRequest("/api/v1/harp/queue", post({ track_id: trackId })),
  lists: () => coreRequest("/api/v1/harp/lists"),
  saveList: (list) => (list.id
    ? coreRequest(`/api/v1/harp/lists/${q(list.id)}`, put({ name: list.name, items: list.items }))
    : coreRequest("/api/v1/harp/lists", post({ name: list.name, items: list.items }))),
  removeList: (id) => coreRequest(`/api/v1/harp/lists/${q(id)}`, { method: "DELETE" }),
  // Shows the member makes, with a public feed served by this Core.
  myShows: () => coreRequest("/api/v1/harp/my-shows"),
  createShow: (body) => coreRequest("/api/v1/harp/my-shows", post(body)),
  myEpisodes: (showId) => coreRequest(`/api/v1/harp/my-shows/${q(showId)}/episodes`),
  addEpisode: (showId, body) => coreRequest(`/api/v1/harp/my-shows/${q(showId)}/episodes`, post(body)),
  submitShow: (showId) => coreRequest(`/api/v1/harp/my-shows/${q(showId)}/submit`, post({})),
  // Live shows started from Harp (the shared lives road).
  lives: () => coreRequest("/api/v1/lives"),
};

/* ---------------- keys ---------------- */

/** The Core's playback key for a Podcast Index episode. */
export function episodeKey(feedId, episodeId) {
  return `pi:${feedId}:${episodeId}`;
}

/** What a playback key names: an episode, a song in the music folder,
 *  a Vault file, or a signed Harp track (whose key is its id). */
export function parseKey(key) {
  const text = String(key || "");
  const pi = /^pi:(\d+):(\d+)$/.exec(text);
  if (pi) return { kind: "episode", feedId: Number(pi[1]), episodeId: Number(pi[2]) };
  if (text.startsWith("music:")) return { kind: "music", path: text.slice(6) };
  if (text.startsWith("vault:")) return { kind: "vault", fileId: text.slice(6) };
  return { kind: "track", trackId: text };
}

/* ---------------- words ---------------- */

/** 3:41, or 1:02:09 for an hour and more. */
export function clock(seconds) {
  const s = Math.max(0, Math.floor(Number(seconds) || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = String(s % 60).padStart(2, "0");
  return h ? `${h}:${String(m).padStart(2, "0")}:${r}` : `${m}:${r}`;
}

/** 38 min, or 1 h 12 min. Empty when the length is not known. */
export function minutes(seconds) {
  const s = Number(seconds) || 0;
  if (s <= 0) return "";
  const m = Math.max(1, Math.round(s / 60));
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

/** Show notes arrive as HTML from the show's feed: plain words only. */
export function cleanText(html) {
  return String(html || "")
    .replace(/<[^>]*>/g, " ")
    .replace(/&nbsp;/g, " ").replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, "\"").replace(/&#39;/g, "'")
    .replace(/\s+/g, " ")
    .trim();
}

/** A date in a short local form, or "" when the feed gave none. */
export function dateWords(unix, now = Date.now()) {
  const n = Number(unix) || 0;
  if (n <= 0) return "";
  const then = new Date(n * 1000);
  const days = Math.floor((now - then.getTime()) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  return then.toLocaleDateString(undefined, { day: "numeric", month: "short", year: then.getFullYear() === new Date(now).getFullYear() ? undefined : "numeric" });
}

/** The Core's refusals, in one plain sentence each. No raw HTTP codes
 *  and no JSON ever reach the member. */
export function harpWords(error) {
  const text = String((error && error.message) || error || "");
  const inner = /"error"\s*:\s*"([^"]+)"/.exec(text);
  const said = inner ? inner[1] : text.replace(/^Error:\s*/, "");
  if (/Podcast Index is not configured|PODCAST_INDEX|HTTP 503/i.test(text)) return "Podcast search is not set up on this computer yet. The owner turns it on in the Core settings.";
  if (/pacing limit|HTTP 429/i.test(text)) return "Today's saving limit is reached. Saving starts again tomorrow.";
  if (/HTTP 40[13]\b|sign in|belongs to the owner|not accepted/i.test(text)) return "This belongs to the owner of this computer. Sign in as the owner to use it.";
  if (/HTTP 502|BAD_GATEWAY|Podcast Index request failed/i.test(text)) return "Podcast Index did not answer. Try again in a moment.";
  if (/Failed to fetch|NetworkError|connection refused|not running|unreachable/i.test(text)) return "Macksie isn't answering yet. It is trying again on its own.";
  if (/no music folder|not lit|unlit|shelf is not/i.test(said)) return "No music folder is set up on this computer yet.";
  const plain = said.replace(/Core returned HTTP \d+:?\s*/i, "").replace(/Core request failed:?\s*/i, "").replace(/\s*\u2014\s*/g, ". ").trim();
  return plain && !/^\{/.test(plain) ? plain : "That did not work. Try again.";
}

/* ---------------- music ---------------- */

export const PLAYABLE_FORMATS = ["mp3", "m4a", "flac", "ogg", "opus", "wav"];

function extension(name) {
  const m = /\.([a-z0-9]+)$/i.exec(String(name || ""));
  return m ? m[1].toLowerCase() : "";
}

export function songTitle(name) {
  return String(name || "").replace(/\.[a-z0-9]+$/i, "");
}

/** One folder of the music shelf, as the Core answers it ({items,total}
 *  with `folder: true` on folders): folders first, songs after, each song
 *  marked playable or not in plain words. */
export function musicView(answer) {
  const items = ((answer && answer.items) || []).map((item) => {
    const isFolder = !!(item && item.folder);
    const name = String((item && item.name) || (item && item.path) || "");
    const format = isFolder ? "" : extension(name);
    const playable = !isFolder && PLAYABLE_FORMATS.includes(format);
    return {
      path: String((item && item.path) || ""),
      name,
      title: isFolder ? name : songTitle(name),
      isFolder,
      count: isFolder ? Number(item.size) || 0 : 0,
      format,
      playable,
      why: isFolder || playable ? "" : format === "wma" ? "WMA songs cannot play here yet." : "This kind of file cannot play here.",
    };
  });
  return { folders: items.filter((i) => i.isFolder), songs: items.filter((i) => !i.isFolder) };
}

/** A song from the folder as a playlist item (the /harp/lists shape). */
export function songItem(song) {
  return { source: "music", key: song.path, title: song.title || songTitle(song.name), by: "" };
}

/** A signed Harp track as a playlist item. Only Vault-held tracks play. */
export function trackItem(track) {
  const ref = String((track && track.audio_ref) || "");
  return ref.startsWith("vault/")
    ? { source: "vault", key: ref.slice(6), title: track.title, by: "", trackId: track.track_id }
    : null;
}

/** Audio files in the member's own Vault (for adding tracks and episodes). */
export function audioFiles(files) {
  return (Array.isArray(files) ? files : []).filter((f) => f && f.visibility === "private" && String(f.content_type || "").startsWith("audio/"));
}
export function imageFiles(files) {
  return (Array.isArray(files) ? files : []).filter((f) => f && f.visibility === "private" && String(f.content_type || "").startsWith("image/"));
}

/** Shuffle a copy (Fisher-Yates); `rand` is injectable for tests. */
export function shuffled(list, rand = Math.random) {
  const out = [...list];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(rand() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

/** Where a run of songs goes next. repeat: "off" | "all" | "one".
 *  Answers the next index, or -1 when the run is over. */
export function nextIndex(at, length, step, repeat) {
  if (!length) return -1;
  if (repeat === "one" && step === 0) return at;
  const next = at + step;
  if (next >= length) return repeat === "all" ? 0 : -1;
  if (next < 0) return 0;
  return next;
}

export const REPEAT_WORDS = { off: "Repeat off", all: "Repeat all", one: "Repeat one song" };
export function nextRepeat(repeat) {
  return repeat === "off" ? "all" : repeat === "all" ? "one" : "off";
}

/* ---------------- podcasts ---------------- */

/** A show from a search answer or a saved show, in one shape. */
export function showView(raw) {
  if (!raw) return null;
  const saved = raw.feed_id !== undefined && raw.id === undefined;
  return {
    id: Number(saved ? raw.feed_id : raw.id) || 0,
    title: String(raw.title || "Untitled show"),
    author: String(raw.author || ""),
    description: cleanText(raw.description),
    art: String((saved ? raw.image : raw.artwork || raw.image) || ""),
    feedUrl: String((saved ? raw.feed_url : raw.url) || ""),
    episodeCount: Number(raw.episodeCount) || 0,
  };
}

/** The body the saved-shows road takes. */
export function saveShowBody(show) {
  const s = show && show.id !== undefined && show.feedUrl !== undefined ? show : showView(show);
  return { feed_id: s.id, title: s.title, author: s.author, description: s.description, image: s.art || null, feed_url: s.feedUrl };
}

/** Who a show's feed asks support to go to (the Podcasting 2.0 value
 *  block, as the Core passes it through). Shown, never paid from here. */
export function valueRecipients(value) {
  const list = value && Array.isArray(value.destinations) ? value.destinations : [];
  return list.map((d) => ({ name: String(d.name || d.type || "Someone"), split: d.split != null ? Number(d.split) : null }));
}

/** One episode, as the room speaks of it. Only https audio plays. */
export function episodeView(raw, show) {
  const audio = /^https:\/\//i.test(String(raw && raw.enclosureUrl)) ? String(raw.enclosureUrl) : "";
  const feedId = show ? show.id : 0;
  return {
    id: Number(raw && raw.id) || 0,
    key: episodeKey(feedId, Number(raw && raw.id) || 0),
    feedId,
    showTitle: show ? show.title : "",
    showArt: show ? show.art : "",
    title: String((raw && raw.title) || "Untitled episode"),
    notes: cleanText(raw && raw.description),
    published: Number(raw && raw.datePublished) || 0,
    duration: Number(raw && raw.duration) || 0,
    art: String((raw && raw.image) || (show && show.art) || ""),
    audio,
    recipients: valueRecipients(raw && raw.value),
  };
}

/** Where the member is in one thing, from its playback record. */
export function resumeView(record, fallbackDuration = 0) {
  if (!record) return { state: "new", at: 0, percent: 0, words: "" };
  const at = Number(record.position_seconds) || 0;
  const length = Number(record.duration_seconds) || Number(fallbackDuration) || 0;
  if (record.finished) return { state: "played", at: 0, percent: 100, words: "Played" };
  if (at <= 5) return { state: "new", at: 0, percent: 0, words: "" };
  const percent = length ? Math.min(99, Math.round((at / length) * 100)) : 0;
  const left = length ? Math.max(0, length - at) : 0;
  return { state: "started", at, percent, words: left ? `${minutes(left)} left` : `Stopped at ${clock(at)}` };
}

/** Playback records by key, for quick lookups. */
export function playbackMap(list) {
  const map = new Map();
  for (const r of Array.isArray(list) ? list : []) if (r && r.episode_key) map.set(r.episode_key, r);
  return map;
}

/** Jump back in: things started and not finished, newest first. Titles
 *  come only from what the room already knows (saved shows, tracks,
 *  song file names); an episode whose title is not known yet is named by
 *  its show, never made up. */
export function jumpBackIn(records, { shows = [], tracks = [], limit = 6 } = {}) {
  const started = (Array.isArray(records) ? records : [])
    .filter((r) => r && !r.finished && Number(r.position_seconds) > 5)
    .sort((a, b) => (Number(b.updated_at_unix) || 0) - (Number(a.updated_at_unix) || 0));
  const out = [];
  for (const r of started) {
    const what = parseKey(r.episode_key);
    const resume = resumeView(r);
    if (what.kind === "episode") {
      const show = shows.find((s) => s.id === what.feedId);
      if (!show) continue;
      out.push({ key: r.episode_key, kind: "episode", title: show.title, sub: `An episode, ${resume.words.toLowerCase()}`, show, resume });
    } else if (what.kind === "music") {
      out.push({ key: r.episode_key, kind: "music", title: songTitle(what.path.split("/").pop()), sub: `Your music, ${resume.words.toLowerCase()}`, item: { source: "music", key: what.path, title: songTitle(what.path.split("/").pop()), by: "" }, resume });
    } else if (what.kind === "track") {
      const track = tracks.find((t) => t.track_id === what.trackId);
      const item = track && trackItem(track);
      if (!item) continue;
      out.push({ key: r.episode_key, kind: "track", title: track.title, sub: `Your track, ${resume.words.toLowerCase()}`, item, resume });
    }
    if (out.length >= limit) break;
  }
  return out;
}

/** New episodes across the shows the member follows: newest first,
 *  played ones left out. `byShow` is [{show, episodes:[raw...]}]. */
export function newEpisodes(byShow, records, limit = 12) {
  const map = records instanceof Map ? records : playbackMap(records);
  const all = [];
  for (const { show, episodes } of Array.isArray(byShow) ? byShow : []) {
    for (const raw of episodes || []) {
      const ep = episodeView(raw, show);
      const r = map.get(ep.key);
      if (r && r.finished) continue;
      all.push(ep);
    }
  }
  return all.sort((a, b) => b.published - a.published).slice(0, limit);
}

/* ---------------- saving for offline ---------------- */

/** One download record, in plain words. Saved episodes live on this
 *  computer's Core, not on a phone. */
export function downloadView(record) {
  const r = record || {};
  const total = Number(r.bytes_total) || 0;
  const done = Number(r.bytes_downloaded) || 0;
  const percent = total ? Math.min(100, Math.round((done / total) * 100)) : 0;
  const words = r.state === "done" ? "Saved on this computer"
    : r.state === "failed" ? `Could not save. ${harpWords(r.error || "")}`
    : r.state === "downloading" ? (total ? `Saving, ${percent}%` : "Saving")
    : "Waiting to save";
  return { id: String(r.download_id || ""), key: String(r.episode_key || ""), title: String(r.title || "Episode"), state: String(r.state || "queued"), percent, words, ready: r.state === "done" };
}

/** The finished download for an episode key, if there is one. */
export function savedCopy(downloads, key) {
  return (Array.isArray(downloads) ? downloads : []).find((d) => d && d.episode_key === key && d.state === "done") || null;
}

/** Is any download still moving (so the room keeps asking)? */
export function downloadsMoving(downloads) {
  return (Array.isArray(downloads) ? downloads : []).some((d) => d && (d.state === "queued" || d.state === "downloading"));
}

/* ---------------- player choices ---------------- */

export const SPEEDS = [0.75, 1, 1.25, 1.5, 1.75, 2];
export const SLEEP_CHOICES = [
  { minutes: 0, words: "Off" },
  { minutes: 15, words: "15 minutes" },
  { minutes: 30, words: "30 minutes" },
  { minutes: 60, words: "1 hour" },
  { minutes: -1, words: "When this ends" },
];
export const SKIP_BACK = 15;
export const SKIP_FORWARD = 30;

/** The playback record the Core keeps for resume. */
export function playbackRecord(key, element, speed) {
  const duration = Number(element && element.duration);
  return {
    episode_key: key,
    position_seconds: Math.floor(Number(element && element.currentTime) || 0),
    duration_seconds: Number.isFinite(duration) ? Math.floor(duration) : 0,
    finished: !!(element && element.ended),
    speed_milli: Math.round((Number(speed) || 1) * 1000),
  };
}

/* ---------------- live ---------------- */

/** Live shows started from Harp that are on the air now. */
export function harpLives(answer) {
  return ((answer && answer.lives) || []).filter((l) => l && (l.app || "ivy") === "harp" && l.on_air);
}

/* ---------------- your own shows ---------------- */

export function feedAddress(show, origin) {
  const base = /^https?:/.test(String(origin || "")) ? String(origin).replace(/\/$/, "") : "";
  return `${base}/api/v1/harp/shows/${show.show_id}/feed.xml`;
}

export function createShowBody(form) {
  return {
    title: String(form.title || "").trim(),
    description: String(form.description || "").trim(),
    author: String(form.author || "").trim(),
    language: String(form.language || "").trim() || "en",
    categories: String(form.categories || "").split(",").map((c) => c.trim()).filter(Boolean),
    artwork_file_id: form.artwork_file_id || null,
  };
}
