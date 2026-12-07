/* Macksie DP1 — Play: the pure heart of the Big Picture games room.
 *
 * Everything here is data shaping over the Core Play API exactly as
 * the Core serves it (core/src/routes/play.rs + core/src/play.rs):
 *
 *   GET  /api/v1/play/systems            -> {member, systems:[{system,
 *          name, total, ready, dim}]}
 *   GET  /api/v1/play/systems/{system}   -> {member, system, name,
 *          entries:[{id, system, title, state:"ready"|"dim",
 *          dim_reason?, has_media, last_played_unix?, play_count?}]}
 *   GET  /api/v1/play/media/{entry_id}   -> the art bytes (cover first)
 *   POST /api/v1/play/launch {entry_id}  -> {member, status:"launched",
 *          command} or an error carrying the dim reason (HTTP 409)
 *
 * The shelf rule (MELEE-ARCADE §3.4) is the Core's, not ours to
 * re-judge: an entry the Core calls ready is lit; an entry it calls
 * dim stands dimmed WITH the Core's own plain reason; struck entries
 * never arrive at all. This module never invents art, never upgrades
 * a dim entry, and never hides one either.
 *
 * Kingdom Kart's citizen facts ride the same honesty: the session
 * note is the host launcher's own file (key=value lines written by
 * launch-kingdom-kart.sh), parsed here verbatim — nothing is made up,
 * and a note that is not standing reads as "nobody is hosting".
 *
 * Pure and injected, in DP0's idiom, so Node tests drive all of it.
 */
"use strict";

/** One shelf as the Play home renders it. A shelf with nothing ready
 *  is dim as a shelf (MELEE-ARCADE §5.3: "a shelf with nothing ready
 *  is dim, never fake-lit"). */
function buildShelf(systemRow) {
  const total = Number(systemRow.total) || 0;
  const ready = Number(systemRow.ready) || 0;
  const dim = Number(systemRow.dim) || Math.max(0, total - ready);
  return {
    system: String(systemRow.system || ""),
    name: String(systemRow.name || systemRow.system || ""),
    total,
    ready,
    dim,
    allDim: total > 0 && ready === 0,
    empty: total === 0,
  };
}

function buildShelves(systemsAnswer) {
  const rows = (systemsAnswer && systemsAnswer.systems) || [];
  return rows.map(buildShelf);
}

/** One entry as a tile / game page renders it. The dim reason is the
 *  Core's own words, carried untouched. */
function entryView(entry) {
  const isDim = entry.state !== "ready";
  return {
    id: String(entry.id || ""),
    system: String(entry.system || ""),
    title: String(entry.title || entry.id || ""),
    state: isDim ? "dim" : "ready",
    isDim,
    dimReason: isDim ? String(entry.dim_reason || "This game cannot be played on this desk.") : null,
    hasMedia: !!entry.has_media,
    lastPlayedUnix: entry.last_played_unix || null,
    playCount: entry.play_count || null,
  };
}

function shelfEntries(shelfAnswer) {
  const entries = (shelfAnswer && shelfAnswer.entries) || [];
  return entries.map(entryView);
}

/** The media road for one entry: the wildcard path, each segment
 *  encoded so titles with spaces and symbols survive the shell's
 *  API-path validation. */
function mediaPath(entryId) {
  const encoded = String(entryId).split("/").map(encodeURIComponent).join("/");
  return `/api/v1/play/media/${encoded}`;
}

/** The launch ask, exactly as the Core's launch road shapes it. */
function launchRequest(entryId) {
  return { method: "POST", path: "/api/v1/play/launch", body: { entry_id: String(entryId) } };
}

/** Search is a client walk of the member's own shelves (the Play API
 *  has no search road; MELEE-ARCADE §5.3 makes the shelf the member's
 *  own, so walking it is a sort of their own library, never a
 *  recommendation). `shelves` is [{shelf, entries:[entryView]}]. */
function searchLibrary(shelves, query) {
  const needle = String(query || "").trim().toLowerCase();
  if (!needle) return [];
  const hits = [];
  for (const { shelf, entries } of shelves || []) {
    for (const entry of entries || []) {
      const hay = `${entry.title} ${entry.system} ${shelf.name}`.toLowerCase();
      if (hay.includes(needle)) hits.push({ entry, shelf });
    }
  }
  return hits;
}

/** Is this entry the Kingdom Kart citizen? Its shelf entry is the
 *  pcgames launcher named for it. */
function isKartEntry(entry) {
  if (!entry) return false;
  const id = String(entry.id || "").toLowerCase();
  const title = String(entry.title || "").toLowerCase();
  return title === "kingdom kart" || id.includes("kingdom kart");
}

/* ---------------- Kingdom Kart: the session note ---------------- */

/** Parse the host launcher's session note (key=value lines). */
function parseKartSession(text) {
  const note = {};
  for (const line of String(text || "").split(/\r?\n/)) {
    const at = line.indexOf("=");
    if (at <= 0) continue;
    note[line.slice(0, at).trim()] = line.slice(at + 1).trim();
  }
  return note;
}

/** The facts a joiner needs, in plain words, from the note as it
 *  stands. `hosting` is false when no note stands — the page then
 *  says nobody is hosting, in so many words. */
function kartSessionFacts(noteText) {
  const note = parseKartSession(noteText);
  if (!note.host || !note.port) {
    return { hosting: false, mode: null, address: null, tailnetAddress: null, password: null, night: null, track: null, started: null };
  }
  return {
    hosting: true,
    mode: note.mode || "session",
    address: `${note.host}:${note.port}`,
    tailnetAddress: note.tailnet ? `${note.tailnet}:${note.port}` : null,
    password: note.password || null,
    night: note.night || null,
    track: note.track || null,
    started: note.started || null,
  };
}

/** Shape a join from the two plain fields the page asks for: the
 *  host's address (host or host:port; the kingdom port 2760 when no
 *  port is written) and the session word. Refusals are plain. */
function kartJoinRequest(address, word) {
  const text = String(address || "").trim();
  const sessionWord = String(word || "").trim();
  if (!text) return { ok: false, reason: "Write the host's address first — the address the host's page shows." };
  if (!sessionWord) return { ok: false, reason: "Write the session word first — the word the host's page shows." };
  const match = text.match(/^([A-Za-z0-9._-]+)(?::(\d{1,5}))?$/);
  if (!match) return { ok: false, reason: "That address does not read as a host address. It should look like 192.168.1.138 or 192.168.1.138:2760." };
  const port = match[2] ? Number(match[2]) : 2760;
  if (port < 1 || port > 65535) return { ok: false, reason: "That port is not a port a game can stand on." };
  return { ok: true, connectNow: `${match[1]}:${port}`, serverPassword: sessionWord };
}

/** The board's summary from leaderboard.json as the keeper writes
 *  it ({tracks:{id:{display, races:[...]}}, nights:[...]}). Counts
 *  only — the page renders the record, it never edits it. */
function kartBoardSummary(board) {
  if (!board || typeof board !== "object") return { totalRaces: 0, nights: 0, tracks: [] };
  const tracks = Object.entries(board.tracks || {}).map(([id, track]) => ({
    id,
    display: (track && track.display) || id,
    races: track && Array.isArray(track.races) ? track.races.length : 0,
  }));
  return {
    totalRaces: tracks.reduce((sum, track) => sum + track.races, 0),
    nights: Array.isArray(board.nights) ? board.nights.length : 0,
    tracks,
  };
}

/* ---------------- DP4: the full boards, the arena, the night ----------------
 *
 * The stores are the contract, each in its own shape (KINGDOM-KART
 * §11, KINGDOM-ARENA "Leaderboards"): the views below carry the
 * record as it stands — rows in the store's own order, the keeper's
 * own sorting where the keeper sorts (the arena's per-mode table),
 * and nothing invented to fill a gap. An empty store reads empty.
 */

/** A race time the way the Kart keeper prints it (its fmt_time):
 *  minutes:seconds.millis past a minute, plain seconds under one. */
function formatRaceTime(seconds) {
  if (seconds === null || seconds === undefined || Number.isNaN(Number(seconds))) return "—";
  const total = Number(seconds);
  const minutes = Math.floor(total / 60);
  const rest = total - minutes * 60;
  if (minutes) return `${minutes}:${rest.toFixed(3).padStart(6, "0")}`;
  return `${total.toFixed(3)}s`;
}

/** A plain clock for match lengths: minutes:seconds, no fractions. */
function formatClock(seconds) {
  const total = Math.max(0, Math.floor(Number(seconds) || 0));
  return `${Math.floor(total / 60)}:${String(total % 60).padStart(2, "0")}`;
}

/** Play time the way the arena keeper prints it: whole minutes. */
function formatPlaytime(seconds) {
  return `${Math.floor((Number(seconds) || 0) / 60)}m`;
}

/** The Kart board, whole: every recorded race on every track, in
 *  the store's order, and every night with its standings. */
/** A plain human date/time for the board. The keeper writes
 *  ts as a local ISO string (2026-11-29T20:00:00); this reads
 *  its parts as written (no timezone shift) and displays them
 *  as "29 Nov 2026, 20:00". Anything it cannot read stands as
 *  it came. Display only — the stored board is never touched. */
function formatBoardDate(ts) {
  if (typeof ts !== "string") return "";
  const m = ts.trim().match(/^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::\d{2}(?:\.\d+)?)?)?(?:Z|[+-]\d{2}:?\d{2})?$/);
  if (!m) return ts;
  const months = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  const month = months[Number(m[2]) - 1];
  if (!month) return ts;
  const date = `${Number(m[3])} ${month} ${m[1]}`;
  return m[4] === undefined ? date : `${date}, ${m[4]}:${m[5]}`;
}

function kartBoardView(board) {
  if (!board || typeof board !== "object") return { empty: true, totalRaces: 0, tracks: [], nights: [] };
  const tracks = Object.entries(board.tracks || {}).map(([id, track]) => ({
    id,
    display: (track && track.display) || id,
    races: (track && Array.isArray(track.races) ? track.races : []).map((race) => ({
      id: race.id || null,
      ts: race.ts || null,
      laps: race.laps || null,
      night: race.night || null,
      fastestLap: race.fastest_lap
        ? { seconds: race.fastest_lap.seconds, by: race.fastest_lap.by }
        : null,
      entries: (Array.isArray(race.entries) ? race.entries : []).map((entry) => ({
        pos: entry.pos, name: entry.name, kart: entry.kart, time: entry.time,
      })),
    })),
  }));
  const nights = (Array.isArray(board.nights) ? board.nights : []).map((night) => ({
    id: night.id || null,
    date: night.date || null,
    raceCount: night.race_count || 0,
    winner: night.winner || null,
    standings: (Array.isArray(night.standings) ? night.standings : []).map((row) => ({
      name: row.name, points: row.points, wins: row.wins, races: row.races,
    })),
  }));
  const totalRaces = tracks.reduce((sum, track) => sum + track.races.length, 0);
  return { empty: totalRaces === 0 && nights.length === 0, totalRaces, tracks, nights };
}

/** Is this entry the Kingdom Clash citizen? Its shelf entry is the
 *  pcgames launcher named for it. */
function isArenaEntry(entry) {
  if (!entry) return false;
  const id = String(entry.id || "").toLowerCase();
  const title = String(entry.title || "").toLowerCase();
  return title === "kingdom clash" || id.includes("kingdom clash");
}

/** The arena session note is the same key=value shape as Kart's
 *  (launch-kingdom-clash.sh writes it). The facts a joiner needs —
 *  there is no session word: Xonotic has no join password, and this
 *  shape does not invent one. */
function arenaSessionFacts(noteText) {
  const note = parseKartSession(noteText);
  if (!note.host || !note.port) {
    return { hosting: false, mode: null, address: null, tailnetAddress: null, map: null, started: null };
  }
  return {
    hosting: true,
    mode: note.mode || "session",
    address: `${note.host}:${note.port}`,
    tailnetAddress: note.tailnet ? `${note.tailnet}:${note.port}` : null,
    map: note.map || null,
    started: note.started || null,
  };
}

/** The arena board, whole: the per-mode tables in the keeper's own
 *  order (most wins, then most frags, then fewest deaths — the sort
 *  its LEADERBOARD.md prints), then every match as recorded. */
function arenaBoardView(board) {
  if (!board || typeof board !== "object") return { empty: true, totalMatches: 0, modes: [], matches: [] };
  const stats = board.stats || {};
  const modes = Object.keys(stats).sort().map((mode) => ({
    mode,
    players: Object.entries(stats[mode] || {}).map(([name, row]) => ({
      name,
      matches: row.matches || 0,
      wins: row.wins || 0,
      frags: row.frags || 0,
      deaths: row.deaths || 0,
      playtime: row.playtime || 0,
      kd: row.deaths ? row.frags / row.deaths : row.frags,
    })).sort((a, b) => (b.wins - a.wins) || (b.frags - a.frags) || (a.deaths - b.deaths)),
  }));
  const matches = (Array.isArray(board.matches) ? board.matches : []).map((match) => ({
    gametype: match.gametype || "",
    map: match.map || "",
    runtime: match.runtime || 0,
    players: (Array.isArray(match.players) ? match.players : []).map((player) => ({
      name: player.name, frags: player.frags || 0, deaths: player.deaths || 0, playtime: player.playtime || 0,
    })).sort((a, b) => b.frags - a.frags),
  }));
  return { empty: matches.length === 0 && modes.length === 0, totalMatches: matches.length, modes, matches };
}

if (typeof window !== "undefined") {
  window.MacksiePlay = { buildShelf, buildShelves, entryView, shelfEntries, mediaPath, launchRequest, searchLibrary, isKartEntry, parseKartSession, kartSessionFacts, kartJoinRequest, kartBoardSummary, formatRaceTime, formatBoardDate, formatClock, formatPlaytime, kartBoardView, isArenaEntry, arenaSessionFacts, arenaBoardView };
}
if (typeof module !== "undefined" && module.exports) {
  module.exports = { buildShelf, buildShelves, entryView, shelfEntries, mediaPath, launchRequest, searchLibrary, isKartEntry, parseKartSession, kartSessionFacts, kartJoinRequest, kartBoardSummary, formatRaceTime, formatBoardDate, formatClock, formatPlaytime, kartBoardView, isArenaEntry, arenaSessionFacts, arenaBoardView };
}
