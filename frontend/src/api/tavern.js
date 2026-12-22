/* Tavern: the pure logic and the Core roads of the chat rooms app.
 *
 * Every road named here already stands in the Core:
 *   core/src/routes/rooms.rs     the rooms beside the boards: the list,
 *                                one room and its kept lines, open and
 *                                close (the board's host), the host's
 *                                guards (slow mode, troll names), join
 *                                under a screen name, leave, heartbeat
 *                                (presence), speak, Rise marks, pin to
 *                                the board, report to the Round Table
 *   core/src/routes/boards.rs    the founded boards (a room opens beside
 *                                one; its host is the board's inviter)
 *   core/src/routes/accounts.rs  /api/v1/accounts/me, for the name the
 *                                member wears by default
 * Nothing here invents a road, and nothing here holds made-up rows: an
 * empty answer is shown as empty. Plain JS (no JSX) so node --test can
 * import it. */
import { coreRequest } from "./coreClient.js";

const post = (body) => ({ method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) });
const q = encodeURIComponent;

/* ---------------- the house's numbers (core/src/chatrooms.rs) ---------------- */

export const KEPT_STRETCH = 50;          // KEPT_STRETCH
export const PIN_RISE_THRESHOLD = 3;     // PIN_RISE_THRESHOLD
export const LINE_MAX = 2000;            // POST_MAX_CHARS
export const NAME_MAX = 40;              // WORN_MAX_CHARS
export const PRESENCE_TTL = 90;          // PRESENCE_TTL_SECONDS
/** A heartbeat well inside the Core's 90 second presence window. */
export const HEARTBEAT_MS = 30000;
/** The Core pushes nothing to a room: the app asks for new lines. */
export const ROOM_POLL_MS = 4000;
export const LOBBY_POLL_MS = 20000;
export const REPORT_MINUTES = 5;

/* ---------------- the roads ---------------- */

const room = (id) => `/api/v1/rooms/${q(id)}`;

export const tavernRoads = {
  list: () => coreRequest("/api/v1/rooms"),
  read: (id) => coreRequest(room(id)),
  open: (id, choices) => coreRequest(`${room(id)}/open`, post(openBody(choices))),
  close: (id) => coreRequest(`${room(id)}/close`, post({})),
  guards: (id, guards) => coreRequest(`${room(id)}/settings`, post(guardsBody(guards))),
  join: (id, screenName) => coreRequest(`${room(id)}/join`, post(joinBody(screenName))),
  leave: (id) => coreRequest(`${room(id)}/leave`, post({})),
  heartbeat: (id) => coreRequest(`${room(id)}/heartbeat`, post({})),
  say: (id, body) => coreRequest(`${room(id)}/posts`, post({ body: String(body || "").trim() })),
  rise: (id, messageId) => coreRequest(`${room(id)}/marks`, post({ message_id: Number(messageId) || 0, mark: "rise" })),
  pin: (id, messageId) => coreRequest(`${room(id)}/pin`, post({ message_id: Number(messageId) || 0 })),
  report: (id, range) => coreRequest(`${room(id)}/report`, post(range || {})),
  boards: () => coreRequest("/api/v1/boards"),
  me: () => coreRequest("/api/v1/accounts/me"),
};

/* ---------------- request bodies ---------------- */

export function joinBody(screenName) {
  const worn = String(screenName || "").trim().slice(0, NAME_MAX);
  return worn ? { worn_name: worn } : {};
}

/** Troll names stand only behind an open door (the Core's admit():
 *  never behind members-only or invited-only), so the body never asks
 *  for them anywhere else. */
export function openBody({ door = "public", invited = [], allowTrolls = false, slowSeconds = 0 } = {}) {
  const d = ["public", "members", "invited"].includes(door) ? door : "public";
  const names = (Array.isArray(invited) ? invited : String(invited || "").split(/[\s,]+/))
    .map((n) => String(n).trim().toLowerCase()).filter(Boolean);
  return {
    door: d,
    invited: d === "invited" ? [...new Set(names)] : [],
    allow_trolls: d === "public" && !!allowTrolls,
    slow_seconds: Math.max(0, Math.min(3600, Math.floor(Number(slowSeconds) || 0))),
  };
}

export function guardsBody({ slowSeconds, allowTrolls } = {}) {
  const body = {};
  if (slowSeconds !== undefined) body.slow_seconds = Math.max(0, Math.min(3600, Math.floor(Number(slowSeconds) || 0)));
  if (allowTrolls !== undefined) body.allow_trolls = !!allowTrolls;
  return body;
}

/* ---------------- words ---------------- */

export const DOOR_WORDS = { public: "Open to all", members: "Members only", invited: "Invited only" };
export const DOOR_CHOICES = [
  ["public", "Anyone"],
  ["members", "Members only"],
  ["invited", "Invited only"],
];
export const SLOW_CHOICES = [[0, "Off"], [10, "10 seconds"], [60, "1 minute"]];
export const FAMILY_WORDS = "The family version has no chat rooms.";

export const tavernWords = {
  title: "Tavern",
  line: "Hang out and talk in chat rooms.",
  lobbyHint: "Pick a room, wear a screen name, and talk with whoever is there right now.",
  fades: (kept = KEPT_STRETCH) => `Talk fades after the last ${kept} lines.`,
  noRooms: "No rooms are open right now.",
  noRoomsHow: "A room opens beside a Plaza board, by that board's host. If you host a board, make its room with the plus button.",
  first: "No one has said anything yet. Say something.",
  pinned: "Pinned to the board",
  privateTalk: "Private messages are in Talk, not in Tavern.",
};

export function doorWords(door) {
  return DOOR_WORDS[door] || "Open to all";
}

export function doorBanner(door, kept = KEPT_STRETCH) {
  const lead = door === "members" ? "Members only." : door === "invited" ? "Invited only." : "Open room.";
  return `${lead} ${tavernWords.fades(kept)}`;
}

export function slowWords(seconds) {
  const s = Number(seconds) || 0;
  if (s <= 0) return "";
  if (s % 60 === 0) return `Slow mode: one line every ${s / 60 === 1 ? "minute" : `${s / 60} minutes`}.`;
  return `Slow mode: one line every ${s} seconds.`;
}

export function hereWords(count) {
  const n = Number(count) || 0;
  return n === 1 ? "1 here" : `${n} here`;
}

/** The Core's sentences, made plain for the face: no em dashes, no raw
 *  HTTP codes, no JSON. */
export function plainWords(error) {
  let text = String((error && error.message) || error || "").trim();
  text = text.replace(/^Error:\s*/, "");
  if (!text || /HTTP \d{3}|invalid response|Failed to fetch|NetworkError|Core request failed/i.test(text)) {
    return "Tavern could not reach the Core just now. Try again in a moment.";
  }
  if (/name or word not accepted/i.test(text)) return "Sign in to Macksie to use Tavern.";
  if (isFamilyRefusal(text)) return FAMILY_WORDS;
  return text.replace(/\s*\u2014\s*/g, ": ").replace(/\s*\u2013\s*/g, ", ");
}

export function isFamilyRefusal(error) {
  return /family version has no chatrooms/i.test(String((error && error.message) || error || ""));
}

/* ---------------- screen names and troll masks ---------------- */

/** The house spells a troll mask `troll:<mask>` (chatrooms::is_costume). */
export function isMask(worn) {
  return String(worn || "").startsWith("troll:");
}

/** The name a line or a person is shown under. */
export function shownName(worn) {
  const text = String(worn || "");
  return isMask(text) ? `${text.slice(6) || "troll"} (troll)` : text;
}

export function maskWorn(mask) {
  const m = String(mask || "").trim().replace(/^troll:/, "");
  return m ? `troll:${m}`.slice(0, NAME_MAX) : "";
}

export function screenNameProblem(name) {
  const text = String(name || "").trim();
  if (text.length > NAME_MAX) return `A screen name is at most ${NAME_MAX} letters.`;
  return "";
}

/* ---------------- views ---------------- */

export function lobbyRoom(raw) {
  const r = raw || {};
  const presence = Array.isArray(r.presence) ? r.presence : [];
  return {
    topicId: String(r.topic_id || ""),
    name: String(r.name || "A room"),
    host: String(r.host || ""),
    door: ["public", "members", "invited"].includes(r.door) ? r.door : "public",
    allowTrolls: !!r.allow_trolls,
    slowSeconds: Number(r.slow_seconds) || 0,
    kept: Number(r.kept_stretch) || KEPT_STRETCH,
    here: presence.length,
    hereNames: presence.map((p) => String(p.worn_name || p.member || "")).filter(Boolean),
    link: String(r.link || ""),
  };
}

/** The lobby: every open room the Core lets this member see, the
 *  busiest first (the prototype's "sorted by how many are here"). */
export function lobbyView(answer) {
  const rooms = (answer && Array.isArray(answer.rooms) ? answer.rooms : []).map(lobbyRoom).filter((r) => r.topicId);
  rooms.sort((a, b) => b.here - a.here || a.name.localeCompare(b.name));
  return { member: answer && answer.member ? String(answer.member) : "", rooms };
}

export function lineView(raw, pinnedSet) {
  const m = raw || {};
  const worn = String(m.worn_name || m.author || "");
  const id = Number(m.id) || 0;
  return {
    id,
    author: String(m.author || ""),
    worn,
    shown: shownName(worn),
    mask: isMask(worn),
    body: String(m.body || ""),
    at: Number(m.at) || 0,
    pinned: !!m.pinned || !!(pinnedSet && pinnedSet.has(id)),
  };
}

export function roomView(raw) {
  const base = lobbyRoom(raw);
  const messages = raw && Array.isArray(raw.messages) ? raw.messages : [];
  return {
    ...base,
    invited: raw && Array.isArray(raw.invited) ? raw.invited.map(String) : [],
    presence: (raw && Array.isArray(raw.presence) ? raw.presence : []).map(personView),
    lines: messages.map((m) => lineView(m)).sort((a, b) => a.id - b.id),
  };
}

export function personView(raw) {
  const p = raw || {};
  const worn = String(p.worn_name || p.member || "");
  return { member: p.member ? String(p.member) : "", worn, shown: shownName(worn), mask: isMask(worn), joinedAt: Number(p.joined_at) || 0 };
}

/** Who is here: the room's latest read (screen names, fresh every few
 *  seconds), with the member behind each screen name added from the
 *  heartbeat's roster when the member stands in the room (the roster
 *  names accounts; the public read does not). */
export function whoIsHere(readPresence, standingPresence) {
  const seen = (readPresence || []).map((p) => (p && p.shown !== undefined ? p : personView(p)));
  const roster = (standingPresence || []).map((p) => (p && p.shown !== undefined ? p : personView(p)));
  const used = new Set();
  return seen.map((p) => {
    const i = roster.findIndex((r, k) => !used.has(k) && r.worn === p.worn);
    if (i < 0) return p;
    used.add(i);
    return { ...p, member: roster[i].member || p.member };
  });
}

/** "entered the room" and "left the room" lines are seen, never stored:
 *  the Core keeps presence, not arrivals, so Tavern notices who came and
 *  went between two looks while you are in the room. */
export function presenceChange(before, after) {
  const key = (p) => (p.member ? `m:${p.member}` : `w:${p.worn}`);
  const was = new Map((before || []).map((p) => [key(p), p]));
  const now = new Map((after || []).map((p) => [key(p), p]));
  const entered = [...now].filter(([k]) => !was.has(k)).map(([, p]) => p.shown);
  const left = [...was].filter(([k]) => !now.has(k)).map(([, p]) => p.shown);
  return { entered, left };
}

/** The boards this member hosts that carry no open room yet: the only
 *  places a room can be made (the Core: "Only the board's host may open
 *  its room"; a board's host is its founding inviter). */
export function boardsToOpen(boardsAnswer, member, openRooms) {
  const me = String(member || (boardsAnswer && boardsAnswer.member) || "");
  const open = new Set((openRooms || []).map((r) => r.topicId));
  const seen = new Set();
  return (boardsAnswer && Array.isArray(boardsAnswer.boards) ? boardsAnswer.boards : [])
    .filter((b) => b && b.topic_id && String(b.inviter || "") === me && !open.has(b.topic_id))
    .filter((b) => (seen.has(b.topic_id) ? false : seen.add(b.topic_id)))
    .map((b) => ({ topicId: String(b.topic_id), name: String(b.name || (b.gift && b.gift.title) || "A board") }));
}

/** The stretch a report carries: the last few minutes of the kept
 *  lines, or the whole kept stretch when nothing was said that recently. */
export function reportRange(lines, nowSeconds, minutes = REPORT_MINUTES) {
  const list = (lines || []).filter((l) => l && l.id);
  if (!list.length) return null;
  const since = Number(nowSeconds) - minutes * 60;
  const recent = list.filter((l) => l.at >= since);
  const span = recent.length ? recent : list;
  return { from_id: span[0].id, to_id: span[span.length - 1].id };
}

/** Whether this member may ask the Core to pin a line now: the host
 *  any line; anyone standing in the room a line raised by three Rises. */
export function mayPin(line, { isHost = false, standing = false, rise = 0 } = {}) {
  if (!line || line.pinned) return false;
  if (isHost) return true;
  return standing && Number(rise) >= PIN_RISE_THRESHOLD;
}

/** The lines after which a seen arrival is drawn: events anchor to the
 *  last line id seen when they were noticed. */
export function interleave(lines, events) {
  const out = [];
  const byAnchor = new Map();
  for (const e of events || []) {
    const list = byAnchor.get(e.after) || [];
    list.push(e);
    byAnchor.set(e.after, list);
  }
  for (const e of byAnchor.get(0) || []) out.push({ kind: "event", ...e });
  const ids = new Set((lines || []).map((l) => l.id));
  for (const l of lines || []) {
    out.push({ kind: "line", ...l });
    for (const e of byAnchor.get(l.id) || []) out.push({ kind: "event", ...e });
  }
  // Arrivals anchored to a line that has since faded keep their place at the top.
  for (const [after, list] of byAnchor) if (after !== 0 && !ids.has(after)) out.unshift(...list.map((e) => ({ kind: "event", ...e })));
  return out;
}

/* ---------------- this device's choices ---------------- */

export const PREFS_KEY = "macksie.tavern.prefs";
/** The desktop shell hands a room to open (a notification) through this key. */
export const OPEN_KEY = "macksie.tavern.open";
export const DEFAULT_PREFS = { screenName: "", chime: true, entryLines: true, showWho: true };

export function loadPrefs(storage) {
  try {
    const raw = storage && storage.getItem(PREFS_KEY);
    const got = raw ? JSON.parse(raw) : {};
    return {
      screenName: typeof got.screenName === "string" ? got.screenName.slice(0, NAME_MAX) : "",
      chime: got.chime !== false,
      entryLines: got.entryLines !== false,
      showWho: got.showWho !== false,
    };
  } catch { return { ...DEFAULT_PREFS }; }
}

export function savePrefs(storage, prefs) {
  try { if (storage) storage.setItem(PREFS_KEY, JSON.stringify({ ...DEFAULT_PREFS, ...prefs })); } catch { /* a full or absent store keeps the defaults */ }
}

export function takeHandoff(storage) {
  try {
    const id = storage && storage.getItem(OPEN_KEY);
    if (id) storage.removeItem(OPEN_KEY);
    return id || "";
  } catch { return ""; }
}

/* ---------------- what Tavern does not have a road for yet ---------------- */

/** Prototype features with no Core road in this tree. The face shows an
 *  honest note where the design needs the slot; the report lists them. */
export const NOT_YET = {
  away: "Away messages are not built yet: the Core keeps no away message.",
  buddies: "A buddy list with online and away is not built yet. The people below are the ones standing in rooms you can see right now.",
  dmRequests: "Letting room members message you is not built yet. To talk one to one, use Talk.",
  categories: "Room categories are not built yet.",
  keep: "Choosing how much talk a room keeps is not built yet.",
};
