/* Macksie Manor — desktop UI for the embedded macksie-core.
 *
 * Talks to the Core HTTP API on 127.0.0.1:7331. Honest-state rule: a label
 * is only "synced" when /api/v1/kin/delivery-status says so. Everything else
 * is shown as waiting / on-this-device / unknown.
 */
"use strict";

const CORE_BASE = "http://127.0.0.1:7331";
const API = `${CORE_BASE}/api/v1`;
const TROLL_ROOM_SENTENCE = "Save your account to open this room.";
const SIGNED_OUT_SENTENCE = "Sign in first. What is kept here is yours, so it opens only once you are signed in.";
/* [slug, name, one-line purpose, sigil]. Sigils are deliberately drawn from
 * the well-covered symbol blocks — a ward that renders as a tofu box on
 * someone else's machine is not a ward, it is a bug. */
/* [slug, name, one-line purpose, sigil, rail tag].
 *
 * Sigils are deliberately drawn from the well-covered symbol blocks — a ward
 * that renders as a tofu box on someone else's machine is not a ward, it is a
 * bug. Rail tags are the two-word form from the concept art; where the art's
 * tag and this Core's actual behaviour disagree, the behaviour wins. */
/* LEGACY WARD ALIASES — kept so every old #/ward/<slug> road still
 * lands somewhere honest (the generic ward stage, the foretold
 * doors, Kingdom, Plaza, Ivy). The MAP of the house is no longer
 * this list: it is the canonical 33 spaces in faces.js (SPACES),
 * and the home, the rail, and the Modules page all render from
 * that one table. */
const WARDS = [
  ["manor", "Manor", "Your digital home and front door.", "⌂", "Digital Estate"],
  ["plaza", "Plaza", "The public forum. No platform, no algorithm.", "☰", "Social Square"],
  ["herald", "Herald", "Publishing that stays connected to its author.", "☎", "Calls & Meetings"],
  ["portrait", "Portrait", "Photos, albums, profiles, and a gallery worth keeping.", "☺", "Identity & Gallery"],
  ["court", "Court", "Signed proposals, voting, results, and appeals.", "⚖", "Governance"],
  ["vault", "Vault", "Your own cloud, synced across your own devices.", "♜", "Assets & Keys"],
  ["sanctuary", "Sanctuary", "A kinder corner of the internet, on your terms.", "⚓", "Backup & Continuity"],
  ["beacon", "Beacon", "Offline and emergency communication, when all else fails.", "☀", "Alerts & Intel"], // no agenda, just protocol
  ["harp", "Harp", "Listen to music and podcasts.", "♫", "Create & Share"],
  ["tavern", "Tavern", "Hang out and talk in chat rooms.", "\u25A4", "Chat Rooms"],
  ["commons", "Commons", "Read, learn and share what you know.", "\u25A4", "Knowledge Commons"],
  ["ivy", "Ivy", "Video for your people. No opaque feed.", "▶", "Clips & Culture"],
  ["treasury", "Treasury", "Creator terms and collaborator splits. Payments are next.", "⚡", "Funds & Balance"],
  ["patronage", "Patronage", "Signed campaigns and updates. Payments are not connected.", "♥", "Support Creators"],
  ["benevolence", "Benevolence", "Space 5 · The Gifts: Offers & Asks by Place", "\u2740", "Offers & Asks"],
  ["faire", "Faire", "Commerce, marketplace and auctions, Lightning-first.", "⚑", "Market & Auctions"],
  ["guild", "Guild", "Groups and shared projects that stay under members' control.", "⚙", "Plugins & Extensions"],
  ["melee", "Melee", "Bring your game files. Play in your own arcade.", "⚔", "Games & Arcade"],
  ["sentinel", "Sentinel", "Safety tools for people and public spaces.", "◉", "Security & Trust"],
  ["chronicle", "Chronicle", "A private timeline of the people and things you keep.", "▤", "News & Ranking"],
  ["forge", "Forge", "An open home for apps, extensions, and themes.", "⚒", "Code & Repos"],
  ["kingdom", "Kingdom", "A living world, built from Veloren, joined through Macksie.", "♞", "The Living World"],
  ["kingdom-kart", "Macksie Kart", "Open-world social racing where your identity travels with you.", "⚑", "The Racing Universe"],
];

/* What's actually functioning today. Everything else in WARDS is real
 * vision, honestly labeled IN DEV/COMING on the Modules page — but the
 * standing rail is primary navigation, not a roadmap, so it only leads
 * with what a person can actually use right now. [slug, name, tag, sigil,
 * href, external] — `external` means "open in the system browser" rather
 * than navigate the app's own router (used for capabilities, like
 * Syncthing's own UI, that already have a complete working page
 * elsewhere and don't need to be rebuilt inside this shell yet).
 * Aerial stands in this rail beside the spaces: it is its own
 * app, not one of the 33. */
/* The rail: the working faces, named by their canonical space.
 * [slug, name, tag, sigil, href, external] — `external` means "open
 * in the system browser" rather than navigate the app's own router.
 * Every other
 * space stands on the butterfly grid itself, one click away on
 * the home page and the Modules page. */
const FUNCTIONING_NODES = [
  // UI v2: the rail lists spaces only, by their own names, in the order a
  // person reaches for them. Sub-rooms (the Arcade, Patronage, Benevolence,
  // Tally, Proof) open from inside their space, not from the rail.
  // The 16 (founder 2026-12-18), wing by wing.
  ["talk", "Talk", "Messages, calls and email", "\u2706", "#/talk", false],
  ["plaza", "Plaza", "The social feed", "\u25A4", "#/ward/plaza", false],
  ["shops", "Market", "Shops, gifts and the Faire", "\u2740", "#/shops", false],
  ["du", "Dù", "Your settings", "\u2726", "#/du", false],
  ["ivy", "Ivy", "Videos", "\u2767", "#/ward/ivy", false],
  ["harp", "Harp", "Music and podcasts", "\u266B", "#/ward/harp", false],
  ["herald", "Herald", "News and the Soapbox", "\u25A4", "#/ward/herald", false],
  ["library", "Library", "Free books, sounds and films", "\u25A4", "#/library", false],
  ["portrait", "Photos", "Your pictures", "\u263A", "#/photos", false],
  ["filesync", "Vault", "Your files", "\u27F2", "#/files", false],
  ["studio", "Studio", "Edit video, sound and pictures", "\u2692", "#/ward/studio", false],
  ["office", "Office", "Docs, sheets, slides, lists", "\u25A4", "#/office", false],
  ["games", "Melee", "Your games", "\u25B6", "#/games", false],
  ["treasury", "Bank", "Tips, credits and your Score", "\u26A1", "#/ward/treasury", false],
  ["forge", "Forge", "Get apps", "\u2692", "#/ward/forge", false],
  ["lantern", "Lantern", "The web and maps", "\u2600", "#/lantern", false],
];

/* The nine doors the Home app leads with. The other Wards stay reachable
 * from the launcher — this is the front of the house, not the whole Keep.
 *
 * Three are real and answer from the Keep. Six are foretold, and say so in
 * plain words: a door that pitches a room nobody has built yet is honest
 * only while it admits that. See DOOR_PITCHES. */
const DOORS = [
  "manor",
  "portrait",
  "plaza",
  "harp",
  "ivy",
  "kingdom",
  "kingdom-kart",
  "treasury",
  "chronicle",
];

/* The locked one-sentence pitch for each foretold door, plus where to read
 * the longer argument. A door is listed here if and only if it is not yet
 * backed by the Keep — which is what makes this table the single place to
 * check whether the app is telling the truth about what works. */
/* Set this when the public repository exists. Null renders an honest
 * "opens when the app ships" note instead of a link that would 404. */
const CONTRIBUTE_URL = null;

const DOOR_PITCHES = {
  harp: {
    pitch: "Music belongs to musicians. No publishing empire required.",
    vision: "docs/MACKSIE_CANONICAL_VISION.md",
  },
  ivy: {
    pitch: "Video on the viewer's time. Short, medium, long, or an evening.",
    vision: "docs/MACKSIE_CANONICAL_VISION.md",
  },
  "kingdom-kart": {
    pitch: "An open-world social racing universe where your identity, your vehicle, and your creations travel with you.",
    vision: "kingdom-kart/docs/PRIOR_VISION_SUPERTUXKART.md",
  },
  treasury: {
    pitch: "Your money, your keys. Lightning-native, no fake currency, no pay-to-win.",
    vision: "docs/MACKSIE_CANONICAL_VISION.md",
  },
  chronicle: {
    pitch: "The memory of every room. Signed history that cannot be unilaterally erased.",
    vision: "docs/MACKSIE_CANONICAL_VISION.md",
  },
};

/* U+FE0E asks for the text presentation of a symbol. Without it the system
 * emoji font grabs ☎ ⚓ ⚔ and friends and renders them in full colour, which
 * blows a hole straight through the gold-on-black contract. */
function textGlyph(glyph) {
  return glyph + "\uFE0E";
}

/* UI v2: the rails draw the same line icons as the butterfly, found by
 * the entry's name (a space name, or one of the shell's own doors);
 * anything unknown keeps its text glyph. */
const RAIL_UI_ICONS = { "Home": "home", "Everything": "list", "Dù": "settings", "Aerial": "tv", "My people": "people", "My Lists": "list", "Kin": "people", "Tidings": "bell" };
const RAIL_SPACE_ALIASES = { "Market": 15, "Vault": 32, "Studio": 18, "Office": 24, "Bank": 19, "Melee Arcade": 3, "Patronage": 5, "Benevolence": 5, "Aerial": 11, "Tally": 12, "Proof": 12 };
function railIcon(name, sigil) {
  const icons = window.MacksieIcons;
  if (!icons) return textGlyph(sigil);
  const plain = String(name || "").replace(/\s*\(\d+\)$/, "");
  if (RAIL_UI_ICONS[plain]) return icons.uiIconSvg(RAIL_UI_ICONS[plain], 18);
  const n = RAIL_SPACE_ALIASES[plain] || (FacesLib.SPACES || []).find((sp) => sp.name === plain)?.n;
  return n ? icons.spaceIconSvg(n, 18) : textGlyph(sigil);
}

/* ------------------------------------------------------------------ *
 *  state
 * ------------------------------------------------------------------ */

const state = {
  health: null,
  identity: null,
  device: null,
  network: null,
  announce: null,
  relationships: null,
  kinPeople: null,
  grants: null,
  delivery: null,
  trusted: null,
  notifications: null,
  messages: null,
  files: null,
  comKeys: null,
  album: null,
  ivy: null,
  errors: {},
  // local record of revocations this device issued, keyed by grant_id ->
  // { entryId, delivered }. Persisted so "revoked for future access" is
  // honest across restarts: it reflects THIS device's view, driven by the
  // outbox API state (a delivered outbox entry stops appearing in pending).
  revocations: loadRevocations(),
  seenNotificationIds: new Set(),
};

function loadRevocations() {
  try {
    return JSON.parse(localStorage.getItem("macksie.revocations") || "{}");
  } catch {
    return {};
  }
}

function saveRevocations() {
  localStorage.setItem("macksie.revocations", JSON.stringify(state.revocations));
}

/* ------------------------------------------------------------------ *
 *  helpers
 * ------------------------------------------------------------------ */

function escapeHtml(value) {
  return String(value ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function short(id, n = 12) {
  if (!id) return "—";
  return id.length <= n ? id : `${id.slice(0, n)}…`;
}

function formatBytes(size) {
  if (size == null) return "—";
  if (size < 1024) return `${size} B`;
  if (size < 1024 * 1024) return `${(size / 1024).toFixed(1)} KB`;
  return `${(size / (1024 * 1024)).toFixed(1)} MB`;
}

function toLocal(unix) {
  if (!unix) return "—";
  return new Date(unix * 1000).toLocaleString();
}

function toDate(unix) {
  if (!unix) return "—";
  return new Date(unix * 1000).toLocaleDateString();
}

async function apiGet(path) {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  if (invoke) {
    return invoke("core_request", { method: "GET", path: `/api/v1${path}`, body: null });
  }
  const r = await fetch(`${API}${path}`);
  const text = await r.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    throw new Error(`Invalid response from ${path}`);
  }
  if (!r.ok) {
    throw new Error(data?.error || `HTTP ${r.status}`);
  }
  return data;
}

async function apiPost(path, body) {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  if (invoke) {
    return invoke("core_request", { method: "POST", path: `/api/v1${path}`, body: body || {} });
  }
  const r = await fetch(`${API}${path}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body || {}),
  });
  const text = await r.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    throw new Error(`Invalid response from ${path}`);
  }
  if (!r.ok) {
    throw new Error(data?.error || `HTTP ${r.status}`);
  }
  return data;
}

function readAsBase64(file) {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.split(",")[1] ?? "");
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

function toast(title, body, tone) {
  const root = document.getElementById("toast-root");
  const el = document.createElement("div");
  el.className = `toast ${tone || ""}`;
  el.innerHTML = `<div class="toast-title">${escapeHtml(title)}</div>${escapeHtml(body || "")}`;
  root.appendChild(el);
  setTimeout(() => el.remove(), 8000);
}

function setCorePill() {
  const pill = document.getElementById("core-pill");
  if (state.errors.health) {
    pill.dataset.state = "error";
    pill.textContent = "OFFLINE";
  } else if (state.health?.status === "ok") {
    // the neon hums — core is alive on this node
    pill.dataset.state = "ok";
    pill.textContent = "ONLINE";
  } else {
    pill.dataset.state = "unknown";
    pill.textContent = "CHECKING…";
  }
  setSideUser();
  setBell();
}

/* The system bar's bell: a link to the real notifications inbox (#/inbox),
 * wearing the unread count in words for screen readers and as a badge. */
function setBell() {
  const bell = document.getElementById("sys-bell");
  const badge = document.getElementById("sys-bell-count");
  if (!bell || !badge) return;
  const unread = inboxUnreadCount();
  badge.hidden = unread === 0;
  badge.textContent = unread > 99 ? "99+" : String(unread);
  bell.setAttribute("aria-label", unread
    ? `Notifications: ${unread} unread, open your inbox`
    : "Notifications: open your inbox");
  bell.classList.toggle("has-unread", unread > 0);
}

/* The rail's user card. It shows the identity Core reports and nothing else —
 * no avatar art, no follower counts, no "Pro" chip we cannot back up. */
function setSideUser() {
  const name = document.getElementById("side-user-name");
  const handle = document.getElementById("side-user-handle");
  const dot = document.getElementById("side-user-state");
  if (!name || !handle || !dot) return;
  const identity = state.identity?.identity || "";
  if (identity) {
    name.textContent = identity.split(".")[0].toUpperCase();
    handle.textContent = identity;
  } else {
    name.textContent = "You";
    handle.textContent = state.errors.health ? "Core offline" : "checking Core…";
  }
  dot.dataset.state = state.errors.health ? "error" : state.health?.status === "ok" ? "ok" : "unknown";
  dot.title = state.errors.health ? "This node is not answering" : state.health?.status === "ok" ? "This node is online" : "Node state unknown";
}

/* ------------------------------------------------------------------ *
 *  data fetching
 * ------------------------------------------------------------------ */

async function refreshAll() {
  const requests = [
    ["health", "/health"],
    ["identity", "/identity"],
    ["device", "/device"],
    ["network", "/network"],
    ["announce", "/protocol/announce"],
    ["relationships", "/kin/relationships"],
    ["kinPeople", "/kin/people"],
    ["grants", "/kin/grants"],
    ["delivery", "/kin/delivery-status"],
    ["trusted", "/trusted-devices"],
    ["notifications", "/notifications"],
    ["messages", "/messages"],
    ["files", "/files"],
    ["comKeys", "/com/key"],
    ["album", "/pic/albums/test"],
    ["ivy", "/ivy/videos"],
  ];
  const results = await Promise.allSettled(
    requests.map(([, path]) => apiGet(path)),
  );
  window.applyCoreResults(state, requests, results);

  setCorePill();
  // De-klunk (founder feedback 2026-12-01): this refresh used to rebuild
  // the whole page every ten seconds — while the member was typing in
  // it (the rebuild ate the field and its focus), while a dialog stood
  // over it, and while the window was hidden. The pill and the side
  // card above still update; the page itself re-renders on the next
  // refresh once the member's hands are off it.
  const activeEl = document.activeElement;
  const typingInPage = !!activeEl && /^(INPUT|TEXTAREA|SELECT)$/.test(activeEl.tagName || "")
    && !!document.getElementById("page")?.contains(activeEl);
  if (!dp0.dialog && !dp0.osk && !typingInPage && !document.hidden) render({ routine: true });
  checkNotifications();
}

/* ------------------------------------------------------------------ *
 *  Kin semantics for the UI
 * ------------------------------------------------------------------ */

function relationshipStateLabel(s) {
  switch (s) {
    case "active": return { text: "ACTIVE", tone: "ok" };
    case "proposed": return { text: "PROPOSED", tone: "warn" };
    case "declined": return { text: "DECLINED", tone: "bad" };
    case "ended": return { text: "ENDED", tone: "bad" };
    default: return { text: escapeHtml(s), tone: "neutral" };
  }
}

// How a relationship's other party appears from THIS identity's side.
function otherParty(rel, me) {
  if (rel.party_a_identity === me) {
    return { identity: rel.party_b_identity, label: rel.party_b_label || "no label yet" };
  }
  return { identity: rel.party_a_identity, label: rel.party_a_label || "no label yet" };
}

// Capability -> plain-language permission sentence (KIN_APP_V1 contract).
function capabilitySentence(cap, grant) {
  const subject = grant.audience_identity.split(".")[0] || grant.audience_identity;
  const device = grant.audience_device_id
    ? ` on the device ${short(grant.audience_device_id, 10)}`
    : "";
  const until = grant.expires_at_unix
    ? ` until ${toDate(grant.expires_at_unix)}`
    : " until revoked";
  switch (cap) {
    case "com.message.send":
      return `${subject} may send you encrypted messages${device}${until}.`;
    case "com.message.receive":
      return `You may send encrypted messages to ${subject}${device}${until}.`;
    case "presence.read":
      return `${subject} may see when you are present${device}${until}.`;
    case "pic.album.read":
      return `${subject} may view the album “${grant.resource_id.replace(/^pic\.album\//, "")}”${device}${until}.`;
    case "pic.album.contribute":
      return `${subject} may add photos to the album “${grant.resource_id.replace(/^pic\.album\//, "")}”${device}${until}.`;
    case "files.resource.read":
      return `${subject} may read the resource “${grant.resource_id}”${device}${until}.`;
    case "backup.fragment.store":
      return `${subject} may store encrypted backup fragments${device}${until}. Storing never grants reading.`;
    case "backup.restore.assist":
      return `${subject} may assist restoring a backup${device}${until}.`;
    case "recovery.guardian.participate":
      return `${subject} may participate as a recovery guardian${device}${until}. Recovery is separate from file access.`;
    default:
      return `${subject} has capability “${cap}” on “${grant.resource_id}”${device}${until}.`;
  }
}

function capLabel(cap) {
  const map = {
    "com.message.send": "Talk to me",
    "com.message.receive": "Talk with me",
    "presence.read": "See presence",
    "pic.album.read": "See album",
    "pic.album.contribute": "Contribute to album",
    "files.resource.read": "Read a file",
    "backup.fragment.store": "Store backups",
    "backup.restore.assist": "Assist restore",
    "recovery.guardian.participate": "Recover identity",
  };
  return map[cap] || cap;
}

// Is a grant revoked? Honest source: this device issued the revocation and
// the outbox tracked it. The Core API does not expose a revocation list, so
// we track issued revocations locally and reconcile against delivery-status.
function grantRevokedState(grant) {
  const rec = state.revocations[grant.grant_id];
  if (!rec) return { revoked: false, state: null };
  const stillPending = (state.delivery?.pending_entries || []).some(
    (e) => e.entry_id === rec.entryId,
  );
  if (stillPending) {
    return {
      revoked: true,
      state: {
        text: "REVOCATION WAITING FOR OFFLINE PEER",
        tone: "warn",
      },
    };
  }
  return {
    revoked: true,
    state: {
      text: "REVOKED FOR FUTURE ACCESS",
      tone: "bad",
    },
  };
}

// Per-person honest sync summary from the outbox.
// The brain remembers what the mesh has not yet received.
function personSync(personIdentity) {
  if (!state.delivery) return null;
  const pending = state.delivery.pending_entries.filter(
    (e) => e.audience_identity === personIdentity,
  );
  const pendingKinds = [...new Set(pending.map((e) => e.kind))];
  if (pending.length > 0) {
    return {
      text: `Waiting for ${personIdentity.split(".")[0]}: ${pending.length} ${
        pending.length === 1 ? "event" : "events"
      } pending`,
      tone: "warn",
      detail: pendingKinds.join(", "),
    };
  }
  if (state.delivery.delivered > 0) {
    return { text: "Synced to this device", tone: "ok" };
  }
  return { text: "On this device", tone: "neutral" };
}

/* ------------------------------------------------------------------ *
 *  render dispatcher
 * ------------------------------------------------------------------ */

/* One space as its own desktop app (macksie --app ivy, docs/APPS-PLAN.md):
 * the window is that app alone, and its "home" is its own space. */
const DESKTOP_APP = (typeof window !== "undefined" && window.MACKSIE_APP) || null;
if (DESKTOP_APP) {
  document.documentElement.classList.add("app-mode");
  document.documentElement.dataset.app = DESKTOP_APP.name;
  document.title = DESKTOP_APP.title;
  if (!window.location.hash || window.location.hash === "#/" || window.location.hash === "#") {
    history.replaceState(null, "", DESKTOP_APP.route);
  }
}

function currentPage() {
  if (DESKTOP_APP && (window.location.hash === "" || window.location.hash === "#/" || window.location.hash === "#")) {
    history.replaceState(null, "", DESKTOP_APP.route);
  }
  return window.location.hash.replace(/^#\/?/, "") || "home";
}

// Round 9 — a ROUTINE render (refreshAll's ten-second pass, render({routine:true}))
// is the same room again, not a walk into a room. It keeps what the member
// left: the launcher drawer as it stands, the page's scroll position, open
// <details> sections, and edited-but-unfocused form fields. It also does not
// replay the ward-enter animation. Walking (hashchange) and every action
// that calls render() with no argument keep the old fresh-room behaviour.
// Round 10 — identity, not position. Every remembered thing is keyed by the
// most stable handle it has: its id, else its name, else tag|type|label
// (summary text, placeholder, aria-label, own text) plus its ordinal among
// elements sharing that base. Restoring checks that the target's tag and type
// still match, that the base group has the SAME size as when it was
// snapshotted (a room whose structure shifted is not trusted), and that no id
// is duplicated. Anything ambiguous is skipped rather than guessed.
function pageTag(n) { return String(n.tagName || n.tag || "").toLowerCase(); }
function pageLabel(n) {
  const attr = (k) => (typeof n.getAttribute === "function" ? n.getAttribute(k) : null) || "";
  let label = attr("aria-label") || n.placeholder || "";
  if (!label && pageTag(n) === "details" && typeof n.querySelector === "function") {
    const sm = n.querySelector("summary");
    label = sm ? sm.textContent : "";
  }
  if (!label && /^(button|a)$/.test(pageTag(n))) label = n.textContent || "";
  if (!label && !/^(input|textarea|select|details)$/.test(pageTag(n))) label = "." + String(n.className || "");
  return String(label).replace(/\s+/g, " ").trim().slice(0, 60);
}
function pageBase(n) {
  const tag = pageTag(n);
  if (n.id) return "#" + n.id;
  const type = n.type || "";
  if (n.name) return tag + "|" + type + "|@" + n.name;
  return tag + "|" + type + "|~" + pageLabel(n);
}
function pageIdentities(nodes) {
  const sizes = new Map();
  nodes.forEach((n) => { const b = pageBase(n); sizes.set(b, (sizes.get(b) || 0) + 1); });
  const seen = new Map();
  const ids = new Map();
  nodes.forEach((n) => {
    const base = pageBase(n);
    const ord = seen.get(base) || 0; seen.set(base, ord + 1);
    ids.set(n, { key: base + "|" + ord, base, tag: pageTag(n), type: n.type || "", ambiguous: !!n.id && sizes.get(base) > 1 });
  });
  return { ids, sizes };
}
function pageEntry(n, set) {
  const i = set.ids.get(n);
  return { key: i.key, tag: i.tag, type: i.type, size: set.sizes.get(i.base), ambiguous: i.ambiguous };
}
function pageMatch(n, set, entry) {
  const cur = set.ids.get(n);
  if (!cur || cur.ambiguous || cur.key !== entry.key) return false;
  if (cur.tag !== entry.tag || cur.type !== entry.type) return false;
  return set.sizes.get(cur.base) === entry.size; // structure shifted -> do not trust
}
function pageNodes(el, sel) { return Array.from(el.querySelectorAll(sel)); }

// Round 11 — scrollers get their own, stricter identity. Only elements that can
// scroll (or are scrolled) count, so a non-scrolling sibling never shifts an
// ordinal. Key = id, else nearest ancestor id + tag + label (aria-label,
// data-scroll, class) + ordinal among scrollers sharing that base. A scroller
// is restored only when its key matches AND its group has the same size; an
// id'd scroller is unaffected by other scrollers coming or going. Ambiguous
// (duplicate id, or group size changed) -> skipped, never guessed.
function pageScrollable(n) {
  if (n.scrollTop > 0) return true;
  if (typeof n.scrollHeight !== "number") return true; // unknown (non-DOM) -> candidate
  if (!(n.scrollHeight > n.clientHeight + 1)) return false;
  if (typeof getComputedStyle !== "function" || typeof Node === "undefined" || !(n instanceof Node)) return true;
  return /^(auto|scroll|overlay)$/.test(getComputedStyle(n).overflowY);
}
function pageScrollBase(n, root) {
  if (n.id) return "#" + n.id;
  let anchor = "";
  for (let p = n.parentNode; p && p !== root; p = p.parentNode) { if (p.id) { anchor = "#" + p.id; break; } }
  const attr = (k) => (typeof n.getAttribute === "function" ? n.getAttribute(k) : null) || "";
  const label = attr("aria-label") || attr("data-scroll") || "." + String(n.className || "");
  return anchor + ">" + pageTag(n) + "~" + String(label).replace(/\s+/g, " ").trim().slice(0, 60);
}
function pageScrollers(root) {
  const nodes = pageNodes(root, "*").filter(pageScrollable);
  const sizes = new Map();
  const bases = nodes.map((n) => { const b = pageScrollBase(n, root); sizes.set(b, (sizes.get(b) || 0) + 1); return b; });
  const seen = new Map();
  const ids = new Map();
  nodes.forEach((n, i) => {
    const base = bases[i];
    const ord = seen.get(base) || 0; seen.set(base, ord + 1);
    ids.set(n, { key: base + "|" + ord, tag: pageTag(n), size: sizes.get(base), ambiguous: !!n.id && sizes.get(base) > 1 });
  });
  return { nodes, ids };
}

function snapshotPageState(el) {
  const scrollSet = pageScrollers(el);
  const dets = pageNodes(el, "details");
  const detSet = pageIdentities(dets);
  const fields = pageNodes(el, "input, textarea, select");
  const fieldSet = pageIdentities(fields);
  return {
    top: el.scrollTop,
    nested: scrollSet.nodes.filter((n) => n.scrollTop > 0).map((n) => Object.assign({}, scrollSet.ids.get(n), { top: n.scrollTop })).filter((e) => !e.ambiguous),
    details: dets.map((d) => Object.assign(pageEntry(d, detSet), { open: d.open })).filter((e) => !e.ambiguous),
    fields: fields.map((f) => Object.assign(pageEntry(f, fieldSet), {
      value: f.value, checked: f.checked,
      edited: f.type === "checkbox" || f.type === "radio" ? f.checked !== f.defaultChecked : f.value !== f.defaultValue,
    })).filter((f) => f.edited && !f.ambiguous && f.type !== "password" && f.type !== "file"),
  };
}

function restorePageState(el, snap) {
  const dets = pageNodes(el, "details");
  const detSet = pageIdentities(dets);
  dets.forEach((d) => { const e = snap.details.find((x) => pageMatch(d, detSet, x)); if (e) d.open = e.open; });
  const scrollSet = pageScrollers(el);
  scrollSet.nodes.forEach((n) => {
    const cur = scrollSet.ids.get(n);
    if (cur.ambiguous) return;
    const e = snap.nested.find((x) => x.key === cur.key && x.tag === cur.tag && x.size === cur.size);
    if (e) n.scrollTop = e.top;
  });
  const fields = pageNodes(el, "input, textarea, select");
  const fieldSet = pageIdentities(fields);
  fields.forEach((f) => {
    const e = snap.fields.find((x) => pageMatch(f, fieldSet, x));
    if (!e) return;
    if (f.type === "checkbox" || f.type === "radio") f.checked = e.checked; else f.value = e.value;
  });
  el.scrollTop = snap.top;
}

// Round 10 — a routine rebuild destroys the focused button/link. Remember it by
// identity before the rebuild; afterwards put focus back only if exactly one
// identical control exists again (same tag, id/label, ordinal, group size).
// Text fields never get here (refreshAll skips the rebuild while one has
// focus), and focus outside #page (drawer, dock, dialog) is never touched.
function snapshotFocus(el) {
  const a = document.activeElement;
  if (!a || a === document.body || !el.contains(a) || !/^(button|a)$/.test(pageTag(a))) return null;
  const set = pageIdentities(pageNodes(el, "button, a"));
  if (!set.ids.has(a) || set.ids.get(a).ambiguous) return null;
  return pageEntry(a, set);
}
function restoreFocus(el, snap) {
  if (!snap) return null;
  const a = document.activeElement;
  if (a && /^(input|textarea|select)$/.test(pageTag(a)) && el.contains(a)) return null; // the member is typing
  const nodes = pageNodes(el, "button, a");
  const set = pageIdentities(nodes);
  const hit = nodes.find((n) => pageMatch(n, set, snap));
  if (!hit || hit.disabled) return null;
  hit.focus({ preventScroll: true });
  return hit;
}

/* UI v2 (2026-12-16): the 10-second routine refresh used to rebuild the
 * whole page even when nothing had changed, which made the window
 * flicker. A routine pass now swaps the page only when its HTML differs. */
let lastPageHtml = null;
let lastPageRoute = null;
function setPageHtml(el, routine, html) {
  const route = currentPage();
  if (routine && html === lastPageHtml && route === lastPageRoute && el.childElementCount > 0) return false;
  el.innerHTML = html;
  lastPageHtml = html;
  lastPageRoute = route;
  return true;
}

function render(opts) {
  const routine = !!(opts && opts.routine);
  // The old combined face's address: saved links and pinned layouts
  // still say it, so it lands on Photos (no extra history step).
  if (currentPage() === "ward/portrait") window.history.replaceState(null, "", "#/photos");
  // Lane Tavern (2026-12-22): Rooms became Tavern, a framed room. The old
  // address (saved links, pinned layouts, notifications) lands there.
  if (currentPage() === "rooms") window.history.replaceState(null, "", "#/ward/tavern");
  const route = currentPage();
  // FOUNDER FEEDBACK FIX (2026-12-01 ~21:04): the twelve framed
  // wards used to navigate the WHOLE window to /ui/index.html —
  // and this window has no native frame (decorations: false), so
  // the React rooms' own pages carried no Crown, no MINIMIZE /
  // CLOSE / EXIT, and no way back: the founder was trapped in a
  // window he could not minimize or close. Those rooms now stand
  // in a frame INSIDE this page (the ward/ branch of the chain
  // below), under the Crown that never leaves. The shell never
  // hands its window away again — integratedWardSlug() in
  // faces.js is the one list, and the tests pin that this file
  // contains no whole-window road to /ui.
  const destination = route === "modules" || route.startsWith("ward/") || route === "photos" || route === "files" || route === "kin" || route === "games" || route.startsWith("games/") || route === "search" || route === "lantern" || route === "picker"
    ? "modules"
    : route === "messages" || route === "talk" ? "messages" : route === "profile" || route === "du" ? "profile" : "home";
  document.querySelectorAll(".bottom-dock a").forEach((a) => {
    a.classList.toggle("active", a.dataset.dock === destination);
  });
  renderWardRail(route);
  setSystemWard(route);
  if (!routine) setWardDrawer(false); // walking into a ward always closes the launcher; a routine pass leaves it as the member left it
  const el = document.getElementById("page");
  const kept = routine ? snapshotPageState(el) : null;
  const keptFocus = routine ? snapshotFocus(el) : null;
  // Round 11 — a routine pass over a member who had focused nothing in the page
  // (body focus, or a control outside #page that survives) must not move focus.
  const quietFocus = routine && dp0QuietFocus(el);
  let pageChanged = true;
  if (route === "home") pageChanged = setPageHtml(el, routine, renderManor());
  else if (route === "modules") pageChanged = setPageHtml(el, routine, renderModules());
  else if (route === "house") pageChanged = setPageHtml(el, routine, renderHouse());
  else if (route === "kin") pageChanged = setPageHtml(el, routine, renderKin());
  else if (route === "games" || route.startsWith("games/")) pageChanged = setPageHtml(el, routine, renderPlay(route));
  else if (route === "profile" || route === "photos") pageChanged = setPageHtml(el, routine, renderPhotosFace());
  else if (route === "files") pageChanged = setPageHtml(el, routine, renderFilesFace());
  else if (route === "sync") pageChanged = setPageHtml(el, routine, renderSyncFace());
  else if (route === "mail") pageChanged = setPageHtml(el, routine, renderMailFace());
  else if (route === "tally" || route.startsWith("tally/")) pageChanged = setPageHtml(el, routine, renderTallyFace());
  else if (route === "proof" || route === "proof/book" || route.startsWith("proof/")) pageChanged = setPageHtml(el, routine, renderProofFace());
  else if (route === "sentry" || route === "sentry/add" || route === "sentry/removed" || route.startsWith("sentry/")) pageChanged = setPageHtml(el, routine, renderSentryFace());
  else if (route === "mylists") pageChanged = setPageHtml(el, routine, renderPlannerFace());
  else if (route === "contacts") pageChanged = setPageHtml(el, routine, renderContactsFace());
  else if (route === "inbox") pageChanged = setPageHtml(el, routine, renderInboxFace());
  else if (route === "talk") pageChanged = setPageHtml(el, routine, renderTalkFace());
  else if (route === "know") pageChanged = setPageHtml(el, routine, renderKnowFace());
  else if (route === "invite") pageChanged = setPageHtml(el, routine, renderInviteFace());
  else if (route === "du") pageChanged = setPageHtml(el, routine, renderDuFace());
  else if (route === "office") pageChanged = setPageHtml(el, routine, renderOfficeFace());
  else if (route === "rooms") pageChanged = setPageHtml(el, routine, renderRoomsFace());
  else if (route === "commons") pageChanged = setPageHtml(el, routine, renderCommonsFace());
  else if (route === "library") pageChanged = routine && libraryState.reading ? false : setPageHtml(el, routine, renderLibraryFace());
  else if (route === "aerial") pageChanged = setPageHtml(el, routine, renderAerialFace());
  else if (route === "centre") pageChanged = setPageHtml(el, routine, renderCentreFace());
  else if (route === "shops") pageChanged = setPageHtml(el, routine, renderShopsFace());
  else if (route === "meetings") pageChanged = setPageHtml(el, routine, renderMeetingsFace());
  else if (route === "workbench") pageChanged = setPageHtml(el, routine, renderWorkbenchFace());
  else if (route === "fair") pageChanged = setPageHtml(el, routine, renderFairFace());
  else if (route === "wall") pageChanged = setPageHtml(el, routine, renderWallFace());
  else if (route === "arrange") pageChanged = setPageHtml(el, routine, renderArrangeFace());
  else if (route === "search") pageChanged = setPageHtml(el, routine, renderSearchFace());
  else if (route === "lantern") pageChanged = setPageHtml(el, routine, renderLanternFace());
  else if (route === "picker") pageChanged = setPageHtml(el, routine, renderPickerFace());
  else if (route === "apps") pageChanged = setPageHtml(el, routine, renderAllApps());
  else if (route === "ward/vault") pageChanged = setPageHtml(el, routine, renderVault());
  else if (route === "ward/benevolence") pageChanged = setPageHtml(el, routine, renderBenevolenceFace());
  else if (FacesLib.integratedWardSlug(route)) mountWardFrame(el, renderWardFrame(FacesLib.integratedWardSlug(route)));
  else if (route === "ward/ivy") pageChanged = setPageHtml(el, routine, renderIvy());
  else if (route === "messages") pageChanged = setPageHtml(el, routine, renderCom());
  else if (route.startsWith("ward/")) pageChanged = setPageHtml(el, routine, renderWard(route.slice(5)));
  else pageChanged = setPageHtml(el, routine, renderManor());
  if (routine && !pageChanged) return; // nothing changed: no rebuild, no flicker
  const binding = route === "home" || route === "house" ? "manor"
    : route === "profile" || route === "photos" ? "photos"
    : route === "ward/vault" ? "vault"
    : route === "ward/ivy" ? "ivy"
    : route === "messages" ? "com"
    : route;
  if (["manor", "modules", "kin", "photos", "files", "vault", "com", "plaza", "ivy"].includes(binding)) bindPage(binding);
  if (route === "sync") bindSyncFace();
  if (route === "mail") bindMailFace();
  if (route === "tally" || route.startsWith("tally/")) { bindTallyFace(); loadTallyFace(); }
  if (route === "proof" || route.startsWith("proof/")) { bindProofFace(); loadProofFace(); }
  if (route === "sentry" || route.startsWith("sentry/")) { bindSentryFace(); loadSentryFace(); } else { sentryLeave(); }
  if (route === "mylists") bindPlannerFace();
  if (route === "du") bindDuFace();
  if (route === "contacts") bindContactsFace();
  if (route === "inbox") bindInboxFace();
  if (route === "talk") bindTalkFace();
  if (route === "know") bindKnowFace();
  if (route === "invite") bindInviteFace();
  if (route === "ward/benevolence") bindBenevolenceFace();
  if (route === "rooms") bindRoomsFace();
  if (route === "commons") bindCommonsFace();
  if (route === "library") bindLibraryFace();
  if (route === "aerial") bindAerialFace();
  if (route === "centre") bindCentreFace();
  if (route === "shops") bindShopsFace();
  if (route === "meetings") bindMeetingsFace();
  if (route === "workbench") bindWorkbenchFace();
  if (route === "fair") bindFairFace();
  if (route === "wall") bindWallFace();
  if (route === "arrange") bindArrangeFace();
  if (route === "search") bindSearchFace();
  if (route === "lantern") bindLanternFace();
  if (route === "picker") bindPickerFace();
  if (route !== "rooms") stopRoomsHeartbeat();
  if (route === "apps") bindAllApps();
  if (route === "games" || route.startsWith("games/")) bindPlay(route);
  if (routine) restorePageState(el, kept);
  else { el.scrollTop = 0; playWardEnter(el); }
  // Round 9 — a routine pass must not pull focus out of an open launcher drawer
  if (!(routine && wardDrawerOpen())) dp0AfterRender(route, { quiet: quietFocus });
  // Round 10 — after the focus engine has had its say, put focus back on the control the member was on
  if (routine && keptFocus) {
    const back = restoreFocus(el, keptFocus);
    if (back && dp0.engine) {
      const hit = dp0Collect().find((it) => it.el === back);
      if (hit) dp0.engine.focus(hit.id);
    }
  }
}

/* ------------------------------------------------------------------ *
 *  the shell — system bar, drawer, dock, and the way out
 * ------------------------------------------------------------------ */

function wardEntry(slug) {
  return WARDS.find(([candidate]) => candidate === slug);
}

/** The ward a route is standing in, for the system bar and the rail. */
function activeWardSlug(route) {
  if (route === "home") return "manor";
  if (route === "profile" || route === "photos") return "portrait";
  if (route === "files" || route === "sync") return "filesync";
  if (route === "games" || route.startsWith("games/")) return "games";
  if (route.startsWith("ward/")) return route.slice(5);
  return null;
}

function setSystemWard(route) {
  const label = route === "modules" ? "All 33 Rooms"
    : route === "kin" ? "Kin"
    : route === "games" || route.startsWith("games/") ? "Melee"
    : route === "messages" ? "Messages"
    : route === "talk" ? "Talk"
    : route === "photos" || route === "profile" ? "Photos"
    : route === "files" || route === "sync" ? "Files"
    : route === "mail" ? "Mail"
    : route === "tally" || route.startsWith("tally/") ? "Tally"
    : route === "proof" || route.startsWith("proof/") ? "Proof"
    : route === "sentry" || route.startsWith("sentry/") ? "Sentry"
    : route === "mylists" ? "My Lists"
    : route === "contacts" ? "Contacts"
    : route === "inbox" ? "Notifications"
    : route === "house" ? "This computer"
    : route === "home" ? "Home"
    : route === "know" ? "Lantern"
    : route === "invite" ? "Invite"
    : route === "ward/benevolence" ? "Gifts"
    : route === "rooms" ? "Rooms"
    : route === "commons" ? "Places and businesses"
    : route === "centre" ? "Centre"
    : route === "shops" ? "Shops"
    : route === "meetings" ? "Meetings"
    : route === "workbench" ? "The Workbench"
    : route === "fair" ? "The Fair"
    : route === "wall" ? "The Wall"
    : route === "arrange" ? "Arrange my butterfly"
    : route === "search" ? "Search"
    : route === "lantern" ? "Lantern"
    : route === "picker" ? "Pick your rooms"
    : route === "apps" ? "All Apps"
    : wardEntry(activeWardSlug(route) || "")?.[1] || "Macksie";
  const el = document.getElementById("system-ward-name");
  if (el) el.textContent = label;
  document.title = `Macksie: ${label}`;
}

/** Wards are rooms you walk into, not pages that reload. */
function playWardEnter(el) {
  el.classList.remove("ward-enter");
  void el.offsetWidth; // force the animation to restart on every route
  el.classList.add("ward-enter");
}

function wardDrawerOpen() {
  return !document.getElementById("ward-drawer")?.hidden;
}

function setWardDrawer(open) {
  const drawer = document.getElementById("ward-drawer");
  if (!drawer) return;
  drawer.hidden = !open;
  document.querySelector('[data-dock="modules"]')?.classList.toggle("active", open);
  if (open) drawer.querySelector(".rail-ward")?.focus();
  dp0DrawerTrap(open);
}

// Round 18 — the open launcher is modal, so the focus engine confines arrows / pad to it
// (the engine only knew the controls registered while the drawer was hidden, so after a
// click-open the arrows walked the room behind the scrim). Escape / B / close pop the trap.
function dp0DrawerTrap(open) {
  const eng = typeof dp0 !== "undefined" ? dp0.engine : null;
  if (!eng) return;
  if (!open) {
    if (dp0.drawerTrapped) { dp0.drawerTrapped = false; eng.popTrap(); }
    return;
  }
  const drawer = document.getElementById("ward-drawer");
  if (dp0.drawerTrapped || dp0.dialog || dp0.osk || !drawer) return;
  const items = dp0Collect();
  const ids = items.filter((item) => drawer.contains(item.el)).map((item) => item.id);
  if (!ids.length) return;
  eng.setRoom(currentPage(), items, true); // same room: re-registers the controls, keeps the remembered focus
  dp0.drawerTrapped = true;
  eng.pushTrap(ids, () => {
    if (!dp0.drawerTrapped) return;
    dp0.drawerTrapped = false;
    setWardDrawer(false);
  });
}

/** Desktop-shell commands. Returns null in a plain browser tab. */
function shellInvoke(command, args) {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  return invoke ? invoke(command, args || {}) : null;
}

/** The fullscreen button's word tells the truth about what the next
 *  click does: FULLSCREEN while windowed, RESTORE while fullscreen.
 *  Fullscreen is an opt-in (this button, F11, or the big-picture road)
 *  — the window itself starts windowed and stays that way. */
function syncFullscreenWord(isFullscreen) {
  const word = document.getElementById("sys-fullscreen-word");
  if (word) word.textContent = window.MacksieShellChrome ? window.MacksieShellChrome.fullscreenWord(isFullscreen) : (isFullscreen ? "RESTORE" : "FULLSCREEN");
  const button = document.getElementById("sys-fullscreen");
  if (button) button.setAttribute("aria-label", isFullscreen ? "Restore windowed size" : "Enter fullscreen");
}

function tickClock() {
  const el = document.getElementById("sys-clock");
  if (!el) return;
  el.textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

function bindShell() {
  document.addEventListener("click", (event) => {
    if (event.target?.closest?.("[data-signin]")) document.getElementById("crown-member")?.click();
  });
  tickClock();
  setInterval(tickClock, 15000);

  document.getElementById("sys-quit")?.addEventListener("click", () => {
    if (!shellInvoke("quit_app")) toast("Macksie", "Exit is only available in the desktop shell.", "");
  });
  document.getElementById("sys-minimize")?.addEventListener("click", () => {
    if (!shellInvoke("minimize_window")) toast("Macksie", "Minimize is only available in the desktop shell.", "");
  });
  document.getElementById("sys-close")?.addEventListener("click", () => {
    if (!shellInvoke("close_window")) toast("Macksie", "Close is only available in the desktop shell.", "");
  });
  document.getElementById("sys-fullscreen")?.addEventListener("click", async () => {
    const pending = shellInvoke("toggle_fullscreen");
    if (!pending) { toast("Macksie", "Fullscreen is controlled by the browser here.", ""); return; }
    try { syncFullscreenWord(await pending); } catch { /* the word resyncs on the next toggle */ }
  });

  // The Modules key opens the launcher over whatever ward you are in; the
  // drawer's own header is the way through to the full Modules page.
  document.querySelector('[data-dock="modules"]')?.addEventListener("click", (event) => {
    event.preventDefault();
    setWardDrawer(!wardDrawerOpen());
  });

  const drawer = document.getElementById("ward-drawer");
  drawer?.addEventListener("click", (event) => {
    if (event.target.closest("[data-drawer-close]") || event.target.closest("a")) setWardDrawer(false);
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && wardDrawerOpen()) {
      setWardDrawer(false);
      return;
    }
    // Search is hidden until it works (2026-12-06 ruling), so "/" opens
    // nothing: a shortcut for a control that is not there would be a dead key.
    if (event.key === "F11") {
      event.preventDefault();
      shellInvoke("toggle_fullscreen");
      return;
    }
    if (event.ctrlKey && (event.key === "q" || event.key === "Q")) {
      event.preventDefault();
      shellInvoke("quit_app");
    }
  });

  // Round 7 — the framed room's keyboard ring. A browser hands Tab focus
  // to the room INSIDE the frame, so the frame element itself never
  // matches :focus-visible and the purple ring never showed. The shell
  // sees the one thing it can: a Tab keypress, then its own window going
  // quiet with the frame as the active element. That (and only that —
  // a mouse click into the room has no Tab before it) lights the ring.
  let tabbedAt = 0;
  document.addEventListener("keydown", (event) => { if (event.key === "Tab") tabbedAt = Date.now(); }, true);
  window.addEventListener("blur", () => {
    // the active element only becomes the frame a beat after the blur fires
    setTimeout(() => {
      const frame = document.activeElement;
      if (frame && frame.classList && frame.classList.contains("ward-frame")) {
        // Round 15 — focus has crossed into the room: the shell control that held bp-focused no longer holds focus
        dp0ApplyFocus(null);
        dp0.fromFrame = true; // Round 16 — the next shell focus is the room handing focus back (see dp0InputFocus)
        if (Date.now() - tabbedAt < 500) frame.setAttribute("data-kbd-focus", "true");
      }
    }, 0);
  });
  window.addEventListener("focus", () => {
    document.querySelectorAll(".ward-frame[data-kbd-focus]").forEach((frame) => frame.removeAttribute("data-kbd-focus"));
    // Round 16 — a hand-back lands its focusin in the same turn; anything later is not the hand-back
    setTimeout(() => { dp0.fromFrame = false; }, 0);
  });
  // Round 16 — a click inside a same-origin room is pointing, not keyboard: it ends the Tab ring.
  // (The shell cannot see clicks inside a cross-origin frame; the ring there still ends when the shell regains focus.)
  document.addEventListener("load", (event) => {
    const frame = event.target;
    if (!frame || !frame.classList || !frame.classList.contains("ward-frame")) return;
    try {
      frame.contentDocument.addEventListener("mousedown", () => frame.removeAttribute("data-kbd-focus"), true);
    } catch (_) { /* cross-origin room: the pointer-down listener below is the only signal */ }
  }, true);
  // Round 17 — a cross-origin room is unreadable, but (seen in the Firefox rig) a press inside it is
  // also delivered to the frame element in the shell: target is the .ward-frame itself. That is
  // pointing, never keyboard, so it ends the Tab ring. A same-origin room never reaches this path.
  const frameRingEnd = (event) => {
    const frame = event.target;
    if (frame && frame.classList && frame.classList.contains("ward-frame")) frame.removeAttribute("data-kbd-focus");
  };
  document.addEventListener("pointerdown", frameRingEnd, true);
  document.addEventListener("mousedown", frameRingEnd, true);
}

function wardManifest(slug) {
  return state.announce?.payload?.capabilities?.find((item) => item.ward === slug);
}

function wardState(slug) {
  const status = wardManifest(slug)?.status || "unknown";
  const labels = {
    live: ["LIVE", "ok", "Backed by working local Core state."],
    progress: ["IN DEVELOPMENT", "warn", "A bounded prototype is present; missing behavior remains explicit."],
    foretold: ["FORETOLD", "neutral", "This module is navigable, but it does not claim live data."],
    unknown: ["UNKNOWN", "warn", "Core capability evidence is not currently available."],
  };
  return labels[status] || labels.unknown;
}

function renderWardRail(route) {
  // De-klunk: render() calls this on every pass, and it used to rebuild
  // both rails' innerHTML every time — a standing tax on every refresh.
  // The rails only change when the route (or the ward it stands in)
  // changes, so an unchanged signature keeps the standing DOM.
  const railSignature = `${window.MacksieI18n ? window.MacksieI18n.lang() : "en"}|${route}|${activeWardSlug(route) || ""}|${inboxUnreadCount()}`;
  if (renderWardRail._last === railSignature) return;
  renderWardRail._last = railSignature;
  const rail = document.getElementById("ward-rail");
  const here = activeWardSlug(route);
  const href = (slug) => (slug === "manor" ? "#/" : `#/ward/${slug}`);

  // The standing rail is primary navigation, not the roadmap — it leads
  // with only what's functioning today (see FUNCTIONING_NODES). The full
  // eighteen-Ward vision, honestly labeled by status, stays one click away
  // behind ALL MODULES.
  const nodeLink = ([slug, name, tag, sigil, target, external]) =>
    `<a class="side-ward${slug === here ? " active" : ""}" href="${escapeHtml(target)}"${external ? ' target="_blank" rel="noopener"' : ""}><span class="side-glyph" aria-hidden="true">${railIcon(name, sigil)}</span><span class="side-text"><b>${escapeHtml(name)}</b><small>${escapeHtml(tr(tag))}</small></span></a>`;

  if (rail) {
    const own = (slug, href2, name, sigil, tag, extra = "") =>
      `<a class="side-ward${extra}${route === slug ? " active" : ""}" href="${href2}"><span class="side-glyph" aria-hidden="true">${railIcon(name, sigil)}</span><span class="side-text"><b>${escapeHtml(tr(name))}</b><small>${escapeHtml(tr(tag))}</small></span></a>`;
    const unread = inboxUnreadCount();
    rail.innerHTML = own("home", "#/", "Home", "\u2302", "Your butterfly") +
      own("modules", "#/modules", "Everything", "▦", "The whole list", " side-launcher") +
      FUNCTIONING_NODES.map(nodeLink).join("") +
      own("kin", "#/kin", "Kin", "☍", "Your people", " rail-kin") +
      own("mylists", "#/mylists", "My Lists", "\u2630", "Your lists and habits") +
      own("inbox", "#/inbox", unread ? `Tidings (${unread})` : "Tidings", "\u2709", unread ? `Your Inbox · ${inboxUnreadCount()} unread` : "Your Inbox");
  }

  // The same rail, folded into tiles for the drawer.
  const drawer = document.getElementById("drawer-rail");
  if (drawer) {
    const drawerNodeLink = ([slug, name, tag, sigil, target, external]) =>
      `<a class="rail-ward${slug === here ? " active" : ""}" href="${escapeHtml(target)}"${external ? ' target="_blank" rel="noopener"' : ""} title="${escapeHtml(tag)}"><span aria-hidden="true">${textGlyph(sigil)}</span><b>${escapeHtml(name)}</b></a>`;
    drawer.innerHTML = FUNCTIONING_NODES.map(drawerNodeLink).join("") +
      `<a class="rail-kin${route === "kin" ? " active" : ""}" href="#/kin">My people: who you share with</a>` +
      `<a class="rail-ward${route === "mylists" ? " active" : ""}" href="#/mylists" title="Your lists and habits"><span aria-hidden="true">${textGlyph("\u2630")}</span><b>My Lists</b></a>` +
      `<a class="rail-ward${route === "contacts" ? " active" : ""}" href="#/contacts" title="Your people, by name"><span aria-hidden="true">${textGlyph("\u2706")}</span><b>Kin</b></a>` +
      `<a class="rail-ward${route === "inbox" ? " active" : ""}" href="#/inbox" title="Your notifications"><span aria-hidden="true">${textGlyph("\u2709")}</span><b>${escapeHtml(FacesLib.notificationsDoorLabel(inboxUnreadCount()))}</b></a>`;
  }
}

/* ------------------------------------------------------------------ *
 *  The 33 spaces — the desktop's butterfly (THIRTY-THREE.md).
 *
 * One declarative table (faces.js SPACES, resolved through any
 * member layout standing in window.__MACKSIE_LAYOUT__) drives
 * every rendering of the grid: the home page, the Modules page,
 * and the search. A space with a working face is a door; a space
 * without one is a named tile that is NOT a link — choosing it
 * stands its canon line and its honest note in the detail line
 * under the grid (the porch's pattern), and nothing about it
 * pretends to open a room. The centre (33) is the member: it
 * leads home, to the member's own page, and it is never a door
 * into a fake room.
 * ------------------------------------------------------------------ */

let spaceDetailN = 33; // the space the detail line is standing on

function resolvedSpaces() {
  return FacesLib.resolveSpaces(window.__MACKSIE_LAYOUT__ || null, window.__MACKSIE_KITS__ || null, window.__MACKSIE_GROUPINGS__ || null);
}

/* The first-run picker invitation (Modules Plan Wave 2): it
 * stands on the home and the Modules face only while the
 * picker is owed — the member never answered it and has no
 * arrangement standing. Once answered (or arranged), it never
 * appears again; the picker face itself stays at #/picker. */
function pickerInviteHtml() {
  if (!arrangementLoaded) return "";
  if (!FacesLib.pickerNeeded(window.__MACKSIE_LAYOUT__)) return "";
  return `<p class="hint">New here? <a class="btn" href="#/picker">Pick your rooms</a>: choose what stands on your butterfly, or take the house set. You can change any of it later in Arrange my butterfly.</p>`;
}

/* The member's arrangement, loaded once per session from the
 * Core's arrangement road (the layout file), with the Wall
 * shelf's kit directory beside it. Until it lands — and if the
 * Core cannot be reached — the grid draws the house set, as it
 * always has. A family member's shelf does not stand (the Wall
 * refuses them), so their kit directory stays empty and their
 * parent-set quiet/pins still draw. */
let arrangementLoaded = false;
let arrangementLoading = false;
/* Wave 3: this desk's arrangement standing — the shared
 * arrangement, this desk's copy (differences only) when one
 * stands, and the effective arrangement this desk draws.
 * The grid and home always draw the EFFECTIVE arrangement
 * (__MACKSIE_LAYOUT__), so a desk with its own copy draws
 * its own truth while every other surface is untouched. */
let deskArrangement = null;
async function ensureArrangementLoaded() {
  if (arrangementLoaded || arrangementLoading) return;
  arrangementLoading = true;
  try {
    const desk = await dp0Faces().arrangementDeskRead();
    deskArrangement = desk;
    const arrangement = desk.effective;
    window.__MACKSIE_LAYOUT__ = arrangement;
    try {
      const shelf = await dp0Faces().wallShelf(FacesLib.hangMapFromArrangement(arrangement));
      window.__MACKSIE_KITS__ = FacesLib.kitDirectory(shelf.kits);
    } catch (error) { window.__MACKSIE_KITS__ = {}; }
    try {
      const view = await dp0Faces().groupingsRead();
      window.__MACKSIE_GROUPING_LIST__ = view.groupings;
      window.__MACKSIE_GROUPINGS__ = FacesLib.groupingsById(view.groupings);
    } catch (error) { window.__MACKSIE_GROUPINGS__ = {}; window.__MACKSIE_GROUPING_LIST__ = []; }
    arrangementLoaded = true;
  } catch (error) { /* the house set stands until the Core answers */ }
  arrangementLoading = false;
  if (arrangementLoaded && ["", "#/", "#/modules"].includes(location.hash)) render();
}

function spaceCardHtml(space) {
  const num = String(space.n).padStart(2, "0");
  const search = escapeHtml(`${space.name} ${space.line} ${space.face || ""} ${space.note || ""} ${space.hungKit ? space.hungKit.name : ""}`.toLowerCase());
  const pinBadge = space.pinned ? `<span class="badge warn">PINNED</span>` : "";
  if (space.centre) {
    return `<a class="module-card space-card space-centre" data-module-search="${search}" href="#/">
      <span class="module-number">${num}</span>
      <span class="space-name">${escapeHtml(space.name)}</span>
      <span class="module-subtitle">${escapeHtml(space.line)}</span>
      <span class="badge info">YOU: YOUR OWN PAGE</span></a>`;
  }
  if (space.hungKit) {
    return `<button type="button" class="module-card space-card space-stacked${space.quiet ? " space-quiet" : ""}${space.pinned ? " space-pinned" : ""}" data-module-search="${search}" data-space-detail="${space.n}" aria-pressed="${spaceDetailN === space.n}">
      <span class="module-number">${num}</span>
      <span class="space-name">${escapeHtml(space.name)}</span>
      <span class="module-subtitle">Hangs here: ${escapeHtml(space.hungKit.name)}</span>
      <span class="badge info">A STACK: THE HOME ROOM IS ONE FLIP BEHIND</span>${pinBadge}</button>`;
  }
  if (space.stackCards && space.stackCards.length > 1) {
    return `<button type="button" class="module-card space-card space-stacked${space.quiet ? " space-quiet" : ""}${space.pinned ? " space-pinned" : ""}" data-module-search="${search}" data-space-detail="${space.n}" aria-pressed="${spaceDetailN === space.n}">
      <span class="module-number">${num}</span>
      <span class="space-name">${escapeHtml(space.name)}</span>
      <span class="module-subtitle">A stack of ${space.stackCards.length} cards: the home room first, then your groupings</span>
      <span class="badge info">A STACK: FLIP ITS CARDS BY HAND</span>${pinBadge}</button>`;
  }
  if (space.route) {
    return `<a class="module-card space-card${space.quiet ? " space-quiet" : ""}${space.pinned ? " space-pinned" : ""}" data-module-search="${search}" href="${escapeHtml(space.route)}">
      <span class="module-number">${num}</span>
      <span class="space-name">${escapeHtml(space.name)}</span>
      <span class="module-subtitle">${escapeHtml(space.line)}</span>
      <span class="badge ok">OPENS A ROOM</span>${pinBadge}</a>`;
  }
  return `<button type="button" class="module-card space-card space-nondoor${space.quiet ? " space-quiet" : ""}${space.pinned ? " space-pinned" : ""}" data-module-search="${search}" data-space-detail="${space.n}" aria-pressed="${spaceDetailN === space.n}">
    <span class="module-number">${num}</span>
    <span class="space-name">${escapeHtml(space.name)}</span>
    <span class="module-subtitle">${escapeHtml(space.line)}</span>
    <span class="badge neutral">NAME &amp; LINE, NO DOOR HERE</span>${pinBadge}</button>`;
}

let spaceCardIndex = 0; // the standing card of the detail stack, turned by hand only — never on a timer, never on its own

/** One card of a space's stack, in words: the hung kit, the
 *  home room (labelled, always), or one of the member's own
 *  groupings with its kind and its things named. */
function spaceCardStandingHtml(space, card) {
  if (card.kind === "kit") {
    return `<p><b>Hangs here:</b> ${escapeHtml(card.name)}${card.route ? `: <a href="${escapeHtml(card.route)}">open it</a>` : ": this kit has no door on this desk yet; its name stands here in words."}</p>`;
  }
  if (card.kind === "group") {
    const things = card.items.length ? `: ${escapeHtml(card.items.slice(0, 6).join(", "))}${card.items.length > 6 ? ", …" : ""}` : "";
    return `<p><b>Your grouping:</b> ${escapeHtml(card.name)}: a ${escapeHtml(FacesLib.GROUPING_KIND_WORDS[space.n] || "grouping")} holding ${card.items.length} ${card.items.length === 1 ? "thing" : "things"}${things}.${space.route ? ` <a href="${escapeHtml(space.route)}">Open ${escapeHtml(space.name)}</a> to stand inside it.` : ""}</p>`;
  }
  return `<p><b>Home room:</b> ${escapeHtml(card.name)}${card.route ? `: <a href="${escapeHtml(card.route)}">open the home room</a>` : ""}.</p>`;
}

function spaceDetailHtml() {
  const space = resolvedSpaces().find((s) => s.n === spaceDetailN) || FacesLib.spaceByNumber(33);
  if (!space) return "";
  let standing = "";
  if (space.centre) {
    standing = `<p>${escapeHtml(space.line)}</p><p class="hint">The centre is you. Open <a href="#/">your own page</a>, <a href="#/kin">your people (Kin)</a>, or <a href="#/centre">the Centre room</a> with the Table's cases and the public ledger.</p>`;
  } else if (space.stackCards && space.stackCards.length > 1) {
    const cards = space.stackCards;
    const index = ((spaceCardIndex % cards.length) + cards.length) % cards.length;
    const card = cards[index];
    const label = card.kind === "home" ? "the home room" : card.kind === "kit" ? "the hung kit" : "your grouping";
    standing = `<p>${escapeHtml(space.line)}</p>${spaceCardStandingHtml(space, card)}<p class="hint">Card ${index + 1} of ${cards.length}: ${escapeHtml(label)}. This space holds a stack of cards, turned by hand, nothing here rotates on its own.</p><button type="button" class="btn small" data-space-flip="1">Flip to the next card</button>`;
  } else if (space.route) {
    standing = `<p>${escapeHtml(space.line)}</p><p class="hint">This space opens a room on this desk: <a href="${escapeHtml(space.route)}">${escapeHtml(space.face || space.name)}</a>.</p>`;
    for (const more of space.also || []) standing += `<p class="hint">It has another room: <a href="${escapeHtml(more.route)}">${escapeHtml(more.face || more.name)}</a>.</p>`;
  } else {
    standing = `<p>${escapeHtml(space.line)}</p><p class="hint">${escapeHtml(space.note || "")}</p>`;
  }
  if (space.pinned) standing += `<p class="hint">Pinned: this space wears your accent and stands in your pinned row.</p>`;
  if (space.quiet) standing += `<p class="hint">Quiet: this space sits quieter on your butterfly. It still opens.</p>`;
  // UI v2: the home speaks one plain sentence; the stack flip stays reachable.
  const blurb = window.MacksieIcons && window.MacksieIcons.SPACE_BLURBS && window.MacksieIcons.SPACE_BLURBS[space.n];
  const app16 = currentPage() === "home" && FacesLib.home16For ? FacesLib.HOME16.find((a) => a.n === space.n) : null;
  if (app16) {
    const folded = app16.folds.map((n) => FacesLib.spaceByNumber(n)).filter((f) => f && f.route)
      .map((f) => `<a href="${escapeHtml(f.route)}">${escapeHtml(f.name)}</a>`).join(" · ");
    return `<section class="space-detail" aria-live="polite"><h2 class="section-title">${escapeHtml(app16.name)} <small class="detail-title">${escapeHtml(tr(app16.title))} · ${escapeHtml(tr(FacesLib.HOME16_WINGS[app16.wing]))}</small></h2><p>${escapeHtml(tr(app16.line))}</p>${folded ? `<p class="hint">Also inside: ${folded}</p>` : ""}</section>`;
  }
  if (space.centre && currentPage() === "home") {
    // The Round Table has its own section under the grid now; the line
    // waits quietly until a tile is pointed at.
    return `<section class="space-detail is-idle" aria-live="polite"><p>${escapeHtml(tr(butterflyIsNarrow() ? "Tap a tile to open it." : "Point at a tile to read what it does."))}</p></section>`;
  }
  if (blurb && currentPage() === "home") {
    const flip = space.stackCards && space.stackCards.length > 1 ? ` <button type="button" class="btn small" data-space-flip="1">Next card</button>` : "";
    return `<section class="space-detail" aria-live="polite"><h2 class="section-title">${escapeHtml(space.name)}</h2><p>${escapeHtml(tr(blurb))}</p>${flip}</section>`;
  }
  return `<section class="space-detail" aria-live="polite"><h2 class="section-title">${escapeHtml(String(space.n).padStart(2, "0"))} · ${escapeHtml(space.name)}</h2>${standing}</section>`;
}

function pinnedRowHtml() {
  const pinned = FacesLib.pinnedRow(resolvedSpaces());
  if (pinned.length === 0) return "";
  const chip = (space) => space.route && !space.hungKit
    ? `<a class="pinned-chip" href="${escapeHtml(space.route)}">${escapeHtml(String(space.n).padStart(2, "0"))} · ${escapeHtml(space.name)}${space.hungKit ? `: ${escapeHtml(space.hungKit.name)}` : ""}</a>`
    : `<button type="button" class="pinned-chip" data-space-detail="${space.n}">${escapeHtml(String(space.n).padStart(2, "0"))} · ${escapeHtml(space.name)}${space.hungKit ? `: ${escapeHtml(space.hungKit.name)}` : ""}</button>`;
  return `<div class="pinned-row" aria-label="Your pinned spaces"><span class="pinned-row-label">YOUR ROW: PINNED SPACES</span>${pinned.map(chip).join("")}</div>`;
}

function renderSpaceGrid() {
  return `${pinnedRowHtml()}<div class="module-grid space-grid">${resolvedSpaces().map(spaceCardHtml).join("")}</div>${spaceDetailHtml()}`;
}

/* ------------------------------------------------------------------ *
 *  The butterfly lattice — the HOME (founder feedback fix,
 *  2026-12-01 ~21:04: "where is the butterfly grid? i want it to
 *  match the website"). The home draws the porch's own lattice:
 *  32 flat-top hexagons in the canonical cells, every cell carrying
 *  its space's NAME IN WORDS, the centre circle (Heaven and Hell)
 *  ringed in the wing gradient, and Xu — the butterfly himself, the
 *  founder's name for him — resting at the centre. Doors are links
 *  to the same routes the SPACES table names; non-doors stand
 *  their line in the detail panel under the lattice, the porch's
 *  pattern. Quiet spaces draw quieter, pinned spaces wear the
 *  accent, and a hung kit's name stands under its space's name.
 *  The card grid remains the Modules page's list view; this is
 *  the home.
 * ------------------------------------------------------------------ */

/* Kids and teens (founder 2026-12-18: "we need kids and teens"). A kid
 * (under 13) sees a smaller butterfly: talking to Kin, watching, reading,
 * making and playing. A teen sees everything but money. Grown-up hexes stay
 * in place, folded, so the shape is still the butterfly. */
const KID_APPS = new Set([1, 11, 20, 9, 7, 18, 3, 22, 24]);
const TEEN_HIDDEN = new Set([19, 15]);
function memberAgeBand() {
  const m = window.MacksieSession && window.MacksieSession.member && window.MacksieSession.member();
  return (m && m.ageBand) || "adult";
}
function folded(n) {
  const band = memberAgeBand();
  if (band === "kid") return !KID_APPS.has(n);
  if (band === "teen") return TEEN_HIDDEN.has(n);
  return false;
}

function butterflyCellHtml(cell, R) {
  // The lapis butterfly (2026-12-22): each app is a cut-stone hex tile with
  // a line icon over its name in words. Tiles sit edge to edge; the thin
  // seam between them is the stone's own vein.
  const r = R || 54;
  const small = r < 48;
  if (folded(cell.n)) {
    return `<g class="bfly-hex space folded" aria-hidden="true"><polygon class="shape" points="${cell.points}"></polygon></g>`;
  }
  const classes = `bfly-hex lz-tile${cell.door ? " door" : " space"}${cell.quiet ? " quiet" : ""}${cell.pinned ? " pinned" : ""}`;
  const icon = (window.MacksieIcons && window.MacksieIcons.SPACE_ICONS[cell.n]) || "";
  const label = String(cell.name || "");
  const iconSize = small ? 18 : 22;
  const size = small ? (label.length > 7 ? 11 : 12) : (label.length > 7 ? 12.5 : 13.5);
  const kitLine = cell.hungKitName
    ? `<text class="bfly-kit" x="${cell.x}" y="${cell.y + r * 0.62}" text-anchor="middle">${escapeHtml(cell.hungKitName)}</text>`
    : "";
  const inner = `<g class="lz-lift"><polygon class="shape" points="${cell.points}"></polygon>
    <polygon class="lz-melt" points="${cell.points}" aria-hidden="true"></polygon>
    <polygon class="lz-seam" points="${cell.points}" aria-hidden="true"></polygon>
    <svg class="bfly-icon" x="${cell.x - iconSize / 2}" y="${cell.y - r * 0.46}" width="${iconSize}" height="${iconSize}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${icon}</svg>
    <text class="bfly-name" x="${cell.x}" y="${cell.y + r * 0.3}" text-anchor="middle" font-size="${size}">${escapeHtml(label)}</text>${kitLine}</g>`;
  if (cell.door) {
    return `<a class="${classes}" href="${escapeHtml(cell.route)}" data-space-n="${cell.n}" aria-label="${escapeHtml(cell.name)}: ${escapeHtml(cell.line)}">${inner}</a>`;
  }
  return `<g class="${classes}" tabindex="0" role="button" data-space-detail="${cell.n}" aria-pressed="${spaceDetailN === cell.n}" aria-label="${escapeHtml(cell.name)}: ${escapeHtml(cell.line)}">${inner}</g>`;
}

/* A narrow window (a phone) stands the butterfly upright: each wing is two
 * columns of tiles, so every name stays readable without zooming. */
const BFLY_NARROW_QUERY = "(max-width: 760px)";
function butterflyIsNarrow() {
  return typeof window !== "undefined" && typeof window.matchMedia === "function" && window.matchMedia(BFLY_NARROW_QUERY).matches;
}

/* The stone itself, drawn once per home: lapis blue with pale calcite
 * veins and pyrite flecks (the only gold on the tiles), and a violet
 * that melts outward from the body. Static: nothing here animates, so
 * nothing repaints under a dialog or while someone types. */
function lapisStoneDefs(c, narrow) {
  const flecks = [[22, 31, 1.1], [64, 18, 0.8], [118, 52, 1.2], [171, 23, 0.7], [207, 66, 1], [36, 98, 0.8], [92, 121, 1.3], [149, 101, 0.7], [196, 139, 1.1], [18, 167, 0.9], [71, 188, 0.7], [128, 172, 1], [183, 205, 0.8], [226, 182, 0.7], [52, 226, 1.1], [110, 229, 0.8], [164, 151, 0.6], [11, 61, 0.6]];
  const melt = narrow ? 190 : 340;
  return `<pattern id="lz-stone" patternUnits="userSpaceOnUse" width="240" height="240">
      <rect width="240" height="240" fill="url(#lz-stone-base)"></rect>
      <path class="lz-vein" d="M-10 70C40 52 70 88 120 74S200 40 250 58"></path>
      <path class="lz-vein lz-vein-soft" d="M-10 168C30 150 90 186 140 160S210 132 250 150"></path>
      <path class="lz-vein lz-vein-faint" d="M40 250C60 210 50 170 90 130S120 40 160 -10"></path>
      ${flecks.map(([x, y, r]) => `<circle class="lz-fleck" cx="${x}" cy="${y}" r="${r}"></circle>`).join("")}
    </pattern>
    <linearGradient id="lz-stone-base" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#2C4BC8"></stop><stop offset=".5" stop-color="#1F35A6"></stop><stop offset="1" stop-color="#2A3DB8"></stop></linearGradient>
    <radialGradient id="lz-melt-grad" gradientUnits="userSpaceOnUse" cx="${c.x}" cy="${c.y}" r="${melt}"><stop offset="0" stop-color="#6A2FB8" stop-opacity=".92"></stop><stop offset=".42" stop-color="#5E2B97" stop-opacity=".5"></stop><stop offset="1" stop-color="#3B1768" stop-opacity="0"></stop></radialGradient>
    <radialGradient id="lz-wing-grad" gradientUnits="userSpaceOnUse" cx="${c.x}" cy="${c.y}" r="${melt * 1.1}"><stop offset="0" stop-color="#5E2B97" stop-opacity=".55"></stop><stop offset=".55" stop-color="#2B3FB0" stop-opacity=".2"></stop><stop offset="1" stop-color="#1A2C80" stop-opacity=".1"></stop></radialGradient>
    <radialGradient id="lz-disc-grad" cx=".5" cy=".42" r=".6"><stop offset="0" stop-color="#1B1442"></stop><stop offset="1" stop-color="#07051A"></stop></radialGradient>
    <radialGradient id="lz-body-glow" gradientUnits="userSpaceOnUse" cx="${c.x}" cy="${c.y}" r="${c.r * 3.2}"><stop offset="0" stop-color="#7B3FD0" stop-opacity=".5"></stop><stop offset="1" stop-color="#5E2B97" stop-opacity="0"></stop></radialGradient>`;
}

function renderButterflyHome() {
  // The butterfly is 16 (founder 2026-12-18), finished in lapis (2026-12-21):
  // two wings of eight tiles around the dark centre disc.
  const narrow = butterflyIsNarrow();
  const lattice = FacesLib.lapisHomeCells(resolvedSpaces(), narrow);
  const centre = lattice.centre;
  const R = lattice.hexRadius;
  const xu = narrow ? 0.46 : 0.82;
  return `${pinnedRowHtml()}
  <svg class="bfly-grid lapis-grid${narrow ? " is-narrow" : ""}" viewBox="${lattice.viewBox}" role="group" aria-label="The butterfly: sixteen apps in four wings, around the Centre.">
    <defs>${lapisStoneDefs(centre, narrow)}</defs>
    <circle class="lz-body-glow" cx="${centre.x}" cy="${centre.y}" r="${centre.r * 3.2}" aria-hidden="true"></circle>
    <g class="lz-wings" aria-hidden="true">${lattice.wings.map((w) => `<path class="lz-wing lz-wing-${w.lobe}" d="${w.d}"></path>`).join("")}</g>
    <g class="lz-antennae" aria-hidden="true">${lattice.antennae.map((d) => `<path d="${d}"></path>`).join("")}</g>
    ${lattice.cells.map((cell) => butterflyCellHtml(cell, R)).join("")}
    <a class="bfly-centre" href="#/centre" data-space-detail="33" aria-label="The Round Table: Heaven and Hell. Reports, holds and appeals, in the open.">
      <circle class="bfly-centre-halo" cx="${centre.x}" cy="${centre.y}" r="${centre.r + 7}"></circle>
      <circle class="bfly-centre-ring" cx="${centre.x}" cy="${centre.y}" r="${centre.r}"></circle>
      <circle class="lz-disc-inner" cx="${centre.x}" cy="${centre.y}" r="${centre.r - 6}"></circle>
    </a>
    <g transform="translate(${centre.x} ${centre.y}) scale(${xu}) translate(-50 -50)" aria-hidden="true" class="lz-xu-wrap"><g class="bfly-xu"><use href="#xu-symbol" width="100" height="100"></use></g></g>
  </svg>
  ${spaceDetailHtml()}
  ${roundTableHomeHtml()}`;
}

/* The body of the butterfly, under the grid: its name, a small-caps
 * kicker and one plain sentence (the founder's reference). */
function roundTableHomeHtml() {
  return `<section class="lz-table" aria-labelledby="lz-table-name">
    <p class="lz-kicker">${escapeHtml(tr("Heaven and Hell"))}</p>
    <h2 id="lz-table-name" class="lz-table-name">${escapeHtml(tr("The Round Table"))}</h2>
    <p class="lz-table-line">${escapeHtml(tr("The Round Table keeps Macksie fair: reports, holds and appeals, in the open."))}</p>
    <a class="btn lz-btn-quiet" href="#/centre">${escapeHtml(tr("Open the Round Table"))}</a>
  </section>`;
}

let butterflyWidthWatched = false;
function watchButterflyWidth() {
  if (butterflyWidthWatched || typeof window.matchMedia !== "function") return;
  butterflyWidthWatched = true;
  window.matchMedia(BFLY_NARROW_QUERY).addEventListener?.("change", () => { if (currentPage() === "home") render(); });
}

function bindButterflyHome() {
  watchButterflyWidth();
  // The porch's pattern: hovering or focusing a named space stands
  // its line in the detail panel, before any click.
  // Lapis home: a door tile stands its one plain sentence too, so the
  // line under the butterfly always says what the pointed-at app does.
  document.querySelectorAll(".bfly-hex[data-space-detail], .bfly-centre[data-space-detail], .bfly-hex[data-space-n]").forEach((cell) => {
    const n = () => Number(cell.getAttribute("data-space-detail") || cell.getAttribute("data-space-n")) || 33;
    cell.addEventListener("mouseenter", () => { if (spaceDetailN !== n()) standSpaceDetail(n()); });
    cell.addEventListener("focus", () => { if (spaceDetailN !== n()) standSpaceDetail(n()); });
  });
}

/* ------------------------------------------------------------------ *
 *  The framed wards (founder feedback fix, 2026-12-01 ~21:04).
 *  The twelve integrated wards' rooms (the house's React rooms in
 *  dist/ui) stand in a frame inside the shell page. The Crown —
 *  Xu's anchor, MINIMIZE, FULLSCREEN-or-RESTORE, CLOSE, EXIT —
 *  stands above the frame on every face, and the rail and dock
 *  stay where they always are: no room can take the window's
 *  controls away again, and every room is one click from home.
 * ------------------------------------------------------------------ */

// Round 8 — a routine re-render (refreshAll, every 10s) must not reload the
// framed room: setting innerHTML re-creates the iframe, which reloads the
// room and drops its keyboard focus ring. When the page already holds a
// frame with the same src, the surrounding chrome (header, banner) is
// swapped in place and the live iframe node is never touched.
function mountWardFrame(page, html) {
  const old = page.querySelector(":scope > iframe.ward-frame");
  const tpl = document.createElement("template");
  tpl.innerHTML = html;
  const next = Array.from(tpl.content.children).find((k) => k.matches("iframe.ward-frame"));
  if (old && next && old.getAttribute("src") === next.getAttribute("src")
    && old.getAttribute("title") === next.getAttribute("title")) {
    // the banner may appear or vanish between renders, so swap by side of
    // the frame rather than by index; the iframe node itself never moves
    const kids = Array.from(tpl.content.children);
    const at = kids.indexOf(next);
    Array.from(page.childNodes).forEach((n) => { if (n !== old) n.remove(); });
    kids.slice(0, at).forEach((k) => page.insertBefore(k, old));
    kids.slice(at + 1).forEach((k) => page.appendChild(k));
    return;
  }
  page.innerHTML = html;
}

function renderWardFrame(slug) {
  // UI v2: the framed room draws its own title and sentence; the shell
  // adds nothing above it but the Core banner (when there is one).
  const ward = wardEntry(slug);
  const name = ward ? ward[1] : slug;
  return `${renderCoreBanner()}
    <iframe class="ward-frame ward-frame--full" title="${escapeHtml(name)}" src="${escapeHtml(FacesLib.wardFrameSrc(slug))}" allow="camera; microphone; display-capture; autoplay; fullscreen"></iframe>`;
}

/** Stand one space's line in the detail panel — the shared act
 *  behind the card grid's clicks, the lattice's clicks, and the
 *  lattice's hover/focus (the porch's pattern). */
function standSpaceDetail(n) {
  spaceDetailN = n;
  spaceCardIndex = 0;
  const detail = document.querySelector(".space-detail");
  if (detail) {
    const tmp = document.createElement("div");
    tmp.innerHTML = spaceDetailHtml();
    detail.replaceWith(tmp.firstElementChild);
  }
  document.querySelectorAll("[data-space-detail]").forEach((c) =>
    c.setAttribute("aria-pressed", String(Number(c.getAttribute("data-space-detail")) === spaceDetailN)));
  bindSpaceGrid();
}

function bindSpaceGrid() {
  document.querySelectorAll("[data-space-flip]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const space = resolvedSpaces().find((s) => s.n === spaceDetailN);
      const count = space && space.stackCards ? space.stackCards.length : 1;
      spaceCardIndex = count > 1 ? (spaceCardIndex + 1) % count : 0;
      const detail = document.querySelector(".space-detail");
      if (detail) {
        const tmp = document.createElement("div");
        tmp.innerHTML = spaceDetailHtml();
        detail.replaceWith(tmp.firstElementChild);
        bindSpaceGrid();
      }
    });
  });
  document.querySelectorAll("[data-space-detail]").forEach((card) => {
    card.addEventListener("click", () => {
      standSpaceDetail(Number(card.getAttribute("data-space-detail")) || 33);
    });
  });
  ensureArrangementLoaded();
}

function renderModules() {
  return `<header class="module-head"><div><span class="eyebrow">BUTTERFLY</span><h1 class="page-title">All 33 Rooms</h1><p class="page-sub">Every room in one list. Tap one to open it.</p></div><span class="badge neutral">33 SPACES</span></header>
    ${renderCoreBanner()}
    <p class="hint"><a class="btn" href="#/arrange">Arrange my butterfly</a>: pin your favorites, quiet the rest.</p>
    <p class="hint"><a class="btn" href="#/lantern">Lantern</a>: browse the web. <a class="btn" href="#/search">Search</a>: find anything.</p>
    ${pickerInviteHtml()}
    <label class="module-search"><span>SEARCH THE SPACES</span><input id="module-search" type="search" autocomplete="off" placeholder="Name or purpose" /><small id="module-search-count">33 shown</small></label>
    ${renderSpaceGrid()}`;
}

/* Play — DP1: Big Picture shelves and game pages over the Core Play
 * API (MELEE-ARCADE §5.2/§5.3, PLAY-WITHOUT-RETRODECK §2/§5 DP1).
 *
 * This room replaces the old local RetroDECK scan: the node's own
 * Core is the librarian now. Shelves arrive from GET /play/systems,
 * entries from GET /play/systems/{system} with the Core's shelf-rule
 * state on each one (ready = lit, dim = dimmed with the Core's plain
 * reason, struck = never served). Art is the node's own media at
 * GET /play/media/{entry} — where no art stands, the tile is an
 * honest named tile, never a borrowed picture. Launch is
 * POST /play/launch {entry_id} through the member session, exactly
 * the API's shape (play.js builds the request); RetroDECK remains
 * the invisible engine under that road in DP1, as the plan says.
 *
 * Macksie Kart is a citizen here: its page (and the Kart shelf
 * entry's page) carries host/join over the house's own launcher and
 * session note, through the Rust bridge in src/kart.rs.
 */
const PlayLib = window.MacksiePlay;

let playState = {
  systems: null,          // PlayLib.buildShelves answer
  shelves: new Map(),     // system -> {shelf, entries:[entryView]}
  loading: false,
  error: null,
  kart: null,             // {noteText, board, kartHome}
  kartStatus: "",
  arena: null,            // {noteText, board, arenaHome}
  arenaStatus: "",
  nightStatus: "",
  launchStatus: "",
};
const playMediaCache = new Map(); // entry id -> object URL

function playFixture() { return window.__DP1_FIXTURE__ || null; }

function playCleanError(error) {
  let text = String(error && error.message ? error.message : error);
  text = text.replace(/^Core returned HTTP \d+: /, "");
  try {
    const parsed = JSON.parse(text);
    if (parsed && parsed.error) return parsed.error;
  } catch { /* not JSON — the words stand as they are */ }
  return text;
}

async function playRequest(method, path, body) {
  const fixture = playFixture();
  if (fixture) {
    if (method === "GET" && path === "/api/v1/play/systems") return fixture.systems;
    if (method === "GET" && path.startsWith("/api/v1/play/systems/")) {
      const system = decodeURIComponent(path.slice("/api/v1/play/systems/".length));
      const shelf = fixture.shelves && fixture.shelves[system];
      if (!shelf) throw new Error("No shelf stands under that name.");
      return shelf;
    }
    if (method === "POST" && path === "/api/v1/play/launch") {
      return fixture.launch ? fixture.launch(body) : { member: "fixture", status: "launched", command: "fixture" };
    }
    throw new Error(`The fixture does not serve ${method} ${path}`);
  }
  const token = dp0.session ? dp0.session.accessToken() : null;
  if (!token) {
    throw new Error("Play is your own library, and this house's Core serves it to its member only. Sign in with the chip at the top, then come back to this room.");
  }
  return dp0SessionRequest(method, path, body || null, token);
}

async function playLoadLibrary() {
  if (playState.systems || playState.loading) return;
  playState.loading = true;
  playState.error = null;
  try {
    const answer = await playRequest("GET", "/api/v1/play/systems");
    playState.systems = PlayLib.buildShelves(answer);
    // Walk every shelf once: the home rows, the search walk, and the
    // game pages all read from this one pass over the member's own
    // library (the Core caches its own scan behind a short TTL).
    await Promise.all(playState.systems.map(async (shelf) => {
      try {
        const shelfAnswer = await playRequest("GET", `/api/v1/play/systems/${encodeURIComponent(shelf.system)}`);
        playState.shelves.set(shelf.system, { shelf, entries: PlayLib.shelfEntries(shelfAnswer) });
      } catch {
        playState.shelves.set(shelf.system, { shelf, entries: [] });
      }
    }));
  } catch (error) {
    playState.error = playCleanError(error);
  }
  playState.loading = false;
  refreshPlay();
}

async function playLoadShelf(system) {
  if (playState.shelves.has(system)) return;
  try {
    if (!playState.systems) {
      const answer = await playRequest("GET", "/api/v1/play/systems");
      playState.systems = PlayLib.buildShelves(answer);
    }
    const shelf = (playState.systems || []).find((s) => s.system === system) || { system, name: system, total: 0, ready: 0, dim: 0, allDim: false, empty: true };
    const shelfAnswer = await playRequest("GET", `/api/v1/play/systems/${encodeURIComponent(system)}`);
    playState.shelves.set(system, { shelf, entries: PlayLib.shelfEntries(shelfAnswer) });
  } catch (error) {
    playState.error = playCleanError(error);
  }
  refreshPlay();
}

function playTile(entry, shelf) {
  const href = `#/games/game/${encodeURIComponent(entry.id)}`;
  const sub = entry.isDim
    ? `<span class="play-tile-reason">${escapeHtml(entry.dimReason)}</span>`
    : `<span class="play-tile-sub">${escapeHtml(shelf ? shelf.name : entry.system)}</span>`;
  const art = entry.hasMedia
    ? `<span class="play-art" data-media-id="${escapeHtml(entry.id)}"><span class="play-art-name">${escapeHtml(entry.title)}</span></span>`
    : `<span class="play-art play-art-named"><span class="play-art-name">${escapeHtml(entry.title)}</span></span>`;
  return `<a class="play-tile${entry.isDim ? " play-dim" : ""}" href="${href}">${art}<span class="play-tile-title">${escapeHtml(entry.title)}</span>${sub}</a>`;
}

function playShelfSection(shelf) {
  const data = playState.shelves.get(shelf.system);
  const entries = data ? data.entries : [];
  const shown = entries.slice(0, 12);
  const more = entries.length > shown.length
    ? `<a class="play-tile play-more" href="#/games/shelf/${encodeURIComponent(shelf.system)}"><span class="play-art play-art-named"><span class="play-art-name">The whole shelf &rarr;</span></span><span class="play-tile-title">${entries.length} games</span></a>`
    : "";
  const counts = `${shelf.ready} ready${shelf.dim ? ` · ${shelf.dim} not on this desk` : ""} · ${shelf.total} on the shelf`;
  return `<section class="play-shelf${shelf.allDim ? " play-shelf-dim" : ""}">
    <header class="play-shelf-head"><a class="play-shelf-name" href="#/games/shelf/${encodeURIComponent(shelf.system)}">${escapeHtml(shelf.name)}</a><span class="play-shelf-counts">${escapeHtml(counts)}</span></header>
    <div class="play-row">${shown.map((entry) => playTile(entry, shelf)).join("")}${more}</div>
  </section>`;
}

/* ------------------------------------------------------------------ *
 *  The Game saves section (run 15 lane B) — on the Play face,
 *  beside the shelves. The pure shaping lives in faces.js; here
 *  is state, rendering and binding, in the Phone section's idiom.
 *  Restore asks first, in plain words; nothing here claims a
 *  race works.
 * ------------------------------------------------------------------ */

let savesState = { games: null, status: null, backups: {}, multiplayer: null, loading: false, note: null, pendingRestore: null, pretendoDone: false };

function renderSavesSection() {
  let body = `<h2 class="section-title">${escapeHtml(FacesLib.SAVES_TITLE)}</h2><p>${escapeHtml(FacesLib.SAVES_INTRO)}</p>`;
  if (!savesState.games) {
    return `<div class="card" id="saves-section">${body}<p class="hint">${savesState.loading ? "Reading your game saves…" : "Your game saves have not loaded yet."}</p></div>`;
  }
  for (const game of savesState.games.games) {
    const status = savesState.status ? savesState.status.byGame[game.id] : null;
    body += `<h3>${escapeHtml(game.name)}</h3>`;
    if (game.platform) body += `<p class="hint">${escapeHtml(game.platform)}</p>`;
    body += `<p>${status && status.hasSave ? escapeHtml(status.words) : escapeHtml(FacesLib.savesNoSaveWords(game.name))}</p>`;
    body += `<button class="btn primary" id="saves-sync" type="button">Sync now</button>`;
    if (status && !status.cemuFound) {
      body += `<p>${escapeHtml(FacesLib.SAVES_CEMU_NOT_FOUND)}</p>
        <div class="form-row"><label for="saves-cemu-dir">Cemu data folder</label>
        <input id="saves-cemu-dir" type="text" placeholder="The folder that holds your Cemu data" />
        <p class="hint">Tell Macksie where Cemu keeps its data on this computer.</p></div>
        <button class="btn" id="saves-local-save" type="button">Save</button>`;
    }
    body += `<h3>${escapeHtml(FacesLib.SAVES_BACKUPS_HEADING)}</h3>`;
    const backups = savesState.backups[game.id] || [];
    if (!backups.length) body += `<p class="hint">No older saves are kept yet.</p>`;
    for (const backup of backups) {
      body += `<p>${escapeHtml(backup.words)} <button class="btn" data-saves-restore="${escapeHtml(game.id)}|${escapeHtml(backup.id)}" type="button">Put this save back</button></p>`;
    }
  }
  if (savesState.pendingRestore) {
    body += `<div class="form-note"><p>${escapeHtml(FacesLib.SAVES_RESTORE_CONFIRM)}</p>
      <button class="btn primary" id="saves-restore-confirm" type="button">Put this save back</button>
      <button class="btn" id="saves-restore-cancel" type="button">Cancel</button></div>`;
  }
  const mp = savesState.multiplayer;
  if (mp) {
    body += `<h3>${escapeHtml(FacesLib.SAVES_MULTIPLAYER_HEADING)}</h3>
      <p>${escapeHtml(FacesLib.SAVES_SPLIT_SCREEN)}</p>
      <p>${escapeHtml(FacesLib.SAVES_PRETENDO_EXPLAINER)}</p>`;
    if (savesState.pretendoDone) {
      body += `<p>${escapeHtml(FacesLib.SAVES_PRETENDO_SELECTED)}</p>`;
    } else {
      body += `<p>${escapeHtml(mp.words)}</p>`;
      if (mp.canSelectPretendo) body += `<button class="btn primary" id="saves-pretendo" type="button">Point Cemu at Pretendo</button>`;
    }
  }
  return `<div class="card" id="saves-section">${body}${savesState.note ? `<div class="form-note">${escapeHtml(savesState.note)}</div>` : ""}</div>`;
}

async function loadSavesSection() {
  if (savesState.loading) return;
  savesState.loading = true;
  try {
    const faces = dp0Faces();
    savesState.games = await faces.savesGames();
    savesState.status = await faces.savesStatus();
    savesState.backups = {};
    for (const game of savesState.games.games) {
      savesState.backups[game.id] = (await faces.savesBackups(game.id)).backups;
    }
    savesState.multiplayer = await faces.savesMultiplayer();
  } catch (error) {
    savesState.note = "Game saves could not be read just now. Check your connection and try again.";
  }
  savesState.loading = false;
  refreshPlay();
}

function bindSavesSection(repainted = false) {
  /* Same rule as bindPlay: a load that failed is not restarted by its own repaint. */
  if (savesState.games === null && !savesState.loading && !repainted) loadSavesSection();
  const rerender = () => refreshPlay();
  document.getElementById("saves-sync")?.addEventListener("click", async () => {
    const answer = await dp0Faces().savesSyncNow().catch(() => null);
    if (answer && answer.note) savesState.note = answer.note;
    savesState.games = null; loadSavesSection();
  });
  document.querySelectorAll("[data-saves-restore]").forEach((button) => {
    button.addEventListener("click", () => {
      const [gameId, backupId] = button.getAttribute("data-saves-restore").split("|");
      savesState.pendingRestore = { gameId, backupId };
      rerender();
    });
  });
  document.getElementById("saves-restore-confirm")?.addEventListener("click", async () => {
    const pending = savesState.pendingRestore;
    savesState.pendingRestore = null;
    if (pending) {
      await dp0Faces().savesRestore(pending.gameId, pending.backupId);
      savesState.note = FacesLib.SAVES_RESTORED;
    }
    savesState.games = null; loadSavesSection();
  });
  document.getElementById("saves-restore-cancel")?.addEventListener("click", () => {
    savesState.pendingRestore = null; rerender();
  });
  document.getElementById("saves-pretendo")?.addEventListener("click", async () => {
    savesState.multiplayer = await dp0Faces().savesSelectPretendo();
    savesState.pretendoDone = true;
    rerender();
  });
  document.getElementById("saves-local-save")?.addEventListener("click", async () => {
    const dir = document.getElementById("saves-cemu-dir")?.value || "";
    if (!dir.trim()) { savesState.note = "Type the Cemu data folder first."; rerender(); return; }
    await dp0Faces().savesLocalSetup(dir);
    savesState.games = null; loadSavesSection();
  });
}

/** Melee is one app (founder 2026-12-16: "melee arcade and melee can be
 *  under the same app"): your library, the in-app Arcade, the online
 *  games and your saves, one tab each. */
const PLAY_TABS = [["games", "Library"], ["games/arcade", "Arcade"], ["games/online", "Online"], ["ward/teddy", "Teddy Quest"], ["games/saves", "Saves"]];
function playTabsHtml(active) {
  return `<nav class="play-tabs" aria-label="Melee">${PLAY_TABS.map(([route, word]) =>
    `<a href="#/${route}" class="${route === active ? "on" : ""}"${route === active ? ' aria-current="page"' : ""}>${word}</a>`).join("")}</nav>`;
}
function playHead(active, sub) {
  return `<header class="module-head"><div><h1 class="page-title">Melee</h1><p class="page-sub">${sub}</p></div></header>${playTabsHtml(active)}`;
}
function renderPlayOnline() {
  const kartEntry = findKartEntry();
  return `${playHead("games/online", "Race, fight and keep score with friends.")}
    <div class="play-online"><section class="play-kart-card"><div><h2>Macksie Kart</h2><p>Macksie's own kart racing. Host a race night, join one, and see the board.</p></div><a class="btn" href="#/games/kart">Open Macksie Kart &rarr;</a>${kartEntry ? `<a class="btn secondary" href="#/games/game/${encodeURIComponent(kartEntry.id)}">Its shelf page</a>` : ""}</section>
    <section class="play-kart-card"><div><h2>Macksie Clash</h2><p>Macksie's own arena game. Host a match, join one, and see the board.</p></div><a class="btn" href="#/games/arena">Open Macksie Clash &rarr;</a></section>
    <section class="play-kart-card"><div><h2>The Boards</h2><p>Every race and match from both games, in one place.</p></div><a class="btn" href="#/games/board">Read the boards &rarr;</a></section>
    <section class="play-kart-card"><div><h2>Game Night</h2><p>One act starts the night on both games. The boards stand between rounds.</p></div><a class="btn" href="#/games/night">Open Game Night &rarr;</a></section>
    </div>`;
}
function renderPlaySaves() {
  return `${playHead("games/saves", "Your game saves, kept safe and synced.")}${renderSavesSection()}`;
}
function renderPlayArcade() {
  return `${playHead("games/arcade", "Play classic games right here: bring a game file you own.")}
    <iframe class="ward-frame play-arcade" title="Arcade" src="${escapeHtml(FacesLib.wardFrameSrc("melee"))}" allow="autoplay; fullscreen; gamepad"></iframe>`;
}
function renderPlayHome() {
  let shelvesHtml;
  if (playState.error) shelvesHtml = `${roomErrorHtml(playState.error)}`;
  else if (!playState.systems) shelvesHtml = `<p class="hint">Loading your games&hellip;</p>`;
  else if (!playState.systems.length) shelvesHtml = emptyStateHtml("No games yet. Add a game below, or put games in your RetroDeck folders, and they show here.", `<a class="btn" href="#/">Back to the butterfly</a>`);
  else shelvesHtml = playState.systems.map(playShelfSection).join("");
  return `${playHead("games", "Every game you own, shelf by shelf, ready to play.")}
    <label class="module-search"><span>Search your games</span><input id="play-search" type="search" autocomplete="off" placeholder="A game's name or its system" /><small id="play-search-count"></small></label>
    <p id="play-status" class="hint">${playState.loading ? "Loading your games&hellip;" : ""}</p>
    <div id="play-search-results"></div>
    <div id="play-shelves">${shelvesHtml}</div>
    <details class="play-add"><summary>Add a game to your shelves</summary>${renderPlayUploadCard()}</details>`;
}

function renderPlayShelf(system) {
  const data = playState.shelves.get(system);
  if (playState.error && !data) return `<p class="hint"><a href="#/games">&larr; Play</a></p>${roomErrorHtml(playState.error)}`;
  if (!data) return `<p class="hint"><a href="#/games">&larr; All games</a></p><p class="hint">Loading this shelf&hellip;</p>`;
  const { shelf, entries } = data;
  return `<p class="hint"><a href="#/games">&larr; All shelves</a></p>
    <header class="module-head"><div><h1 class="page-title">${escapeHtml(shelf.name)}</h1><p class="page-sub">${shelf.ready} ready on this desk${shelf.dim ? ` · ${shelf.dim} standing dim, each with its reason` : ""} · ${shelf.total} on the shelf.</p></div></header>
    <div class="play-grid">${entries.map((entry) => playTile(entry, shelf)).join("")}</div>`;
}

function findPlayEntry(entryId) {
  for (const { shelf, entries } of playState.shelves.values()) {
    const entry = entries.find((candidate) => candidate.id === entryId);
    if (entry) return { entry, shelf };
  }
  return null;
}

function findKartEntry() {
  for (const { entries } of playState.shelves.values()) {
    const entry = entries.find((candidate) => PlayLib.isKartEntry(candidate));
    if (entry) return entry;
  }
  return null;
}

function renderPlayGame(entryId) {
  const found = findPlayEntry(entryId);
  if (!found) {
    if (playState.error) return `<p class="hint"><a href="#/games">&larr; Play</a></p>${roomErrorHtml(playState.error)}`;
    return `<p class="hint"><a href="#/games">&larr; All games</a></p><p class="hint">Loading that game&hellip;</p>`;
  }
  const { entry, shelf } = found;
  const shelfHref = `#/games/shelf/${encodeURIComponent(entry.system)}`;
  const played = entry.lastPlayedUnix
    ? `<p class="play-fact">Last played ${escapeHtml(new Date(entry.lastPlayedUnix * 1000).toLocaleDateString())}${entry.playCount ? ` · played ${entry.playCount} time${entry.playCount === 1 ? "" : "s"}` : ""}</p>`
    : "";
  const stateBlock = entry.isDim
    ? `<div class="play-dim-block"><h2>Cannot play this here</h2><p>${escapeHtml(entry.dimReason)}</p></div>`
    : `<p class="play-ready">Ready to play.</p>${played}
       <div class="bp-dialog-actions"><button type="button" class="bp-primary play-launch" id="play-launch" data-entry="${escapeHtml(entry.id)}">&#9654; PLAY</button></div>
       <p id="play-launch-status" class="hint">${escapeHtml(playState.launchStatus || "")}</p>`;
  const kartBox = PlayLib.isKartEntry(entry)
    ? `<section class="play-kart-card"><div><h2>Macksie Kart</h2><p>Host or join from its own page: race nights, the join note and the board.</p></div><a class="btn" href="#/games/kart">Host / Join &rarr;</a></section>`
    : PlayLib.isArenaEntry(entry)
      ? `<section class="play-kart-card"><div><h2>Macksie Clash</h2><p>Host or join from its own page: matches, the join note and the board.</p></div><a class="btn" href="#/games/arena">Host / Join &rarr;</a></section>`
      : "";
  const art = entry.hasMedia
    ? `<div class="play-page-art" data-media-id="${escapeHtml(entry.id)}"><span class="play-art-name">${escapeHtml(entry.title)}</span></div>`
    : `<div class="play-page-art play-art-named"><span class="play-art-name">${escapeHtml(entry.title)}</span></div>`;
  return `<p class="hint"><a href="${shelfHref}">&larr; ${escapeHtml(shelf.name)}</a></p>
    <section class="play-page${entry.isDim ? " play-dim-page" : ""}">${art}
    <div class="play-page-info"><span class="eyebrow">${escapeHtml(shelf.name).toUpperCase()}</span><h1 class="page-title">${escapeHtml(entry.title)}</h1>
    ${stateBlock}</div></section>${kartBox}`;
}

/* ---------------- Macksie Kart's citizen page ---------------- */

function kartFactsHtml() {
  if (!playState.kart) return `<p class="hint">Reading the session note&hellip;</p>`;
  const facts = PlayLib.kartSessionFacts(playState.kart.noteText);
  if (!playState.kart.kartHome) {
    return `<p class="hint">Macksie Kart's folder does not stand on this desk, so there is no session note to read and nothing to host from here.</p>`;
  }
  if (!facts.hosting) {
    return `<p class="play-ready">Nobody is hosting right now. Host a session or a race night below, and the facts a joiner needs will stand here.</p>`;
  }
  const rows = [
    ["Join at", facts.address],
    facts.tailnetAddress ? ["Over the tailnet", facts.tailnetAddress] : null,
    ["Session word", facts.password],
    ["What is running", facts.mode === "night" ? `A race night${facts.night ? ` (${facts.night})` : ""}` : "A session"],
    facts.track ? ["Track", facts.track] : null,
    facts.started ? ["Started", facts.started] : null,
  ].filter(Boolean);
  return `<dl class="play-facts">${rows.map(([k, v]) => `<div><dt>${escapeHtml(k)}</dt><dd>${escapeHtml(v || "")}</dd></div>`).join("")}</dl>
    <p class="hint">A joiner opens this same page on their desk, writes the address and the session word into Join below, and races. The note also syncs to the other desk on its own.</p>`;
}

/* ---------------- the full boards (DP4) ----------------
 * The stores rendered whole: every race, every match, in the
 * store's own order (the arena's per-mode table in the keeper's
 * own sort). These builders serve the two game pages, the Boards
 * room, and the Game Night page — one rendering of the record,
 * everywhere it stands. */

function kartBoardFullHtml(board) {
  const view = PlayLib.kartBoardView(board);
  if (view.empty) return `${emptyStateHtml("No races yet. No night has been recorded either: the first finished race writes the first line here.", "", "compact")}`;
  const parts = [];
  for (const track of view.tracks) {
    parts.push(`<h3>${escapeHtml(track.display)}</h3>`);
    if (!track.races.length) {
      parts.push(`${emptyStateHtml("No races yet on this track.", "", "compact")}`);
      continue;
    }
    for (const race of track.races) {
      const when = race.ts ? ` · ${escapeHtml(PlayLib.formatBoardDate(race.ts))}` : "";
      const laps = race.laps ? ` · ${race.laps} lap${race.laps === 1 ? "" : "s"}` : "";
      const night = race.night ? ` · ${escapeHtml(race.night)}` : "";
      const fastest = race.fastestLap
        ? `<p class="play-fact">Fastest lap: ${escapeHtml(PlayLib.formatRaceTime(race.fastestLap.seconds))} by ${escapeHtml(race.fastestLap.by || "")}</p>`
        : "";
      const rows = race.entries.map((entry) => `<tr><td>${escapeHtml(String(entry.pos))}</td><td>${escapeHtml(entry.name || "")}</td><td>${escapeHtml(entry.kart || "")}</td><td>${escapeHtml(PlayLib.formatRaceTime(entry.time))}</td></tr>`).join("");
      parts.push(`<div class="play-board-race"><p class="play-fact">One race${laps}${when}${night}</p>${fastest}<table class="play-board-table"><thead><tr><th>Place</th><th>Racer</th><th>Kart</th><th>Time</th></tr></thead><tbody>${rows}</tbody></table></div>`);
    }
  }
  if (view.nights.length) {
    parts.push(`<h3>Game nights</h3>`);
    for (const night of view.nights) {
      const head = `${escapeHtml(night.id || "A night")}${night.date ? ` · ${escapeHtml(night.date)}` : ""} · ${night.raceCount} race${night.raceCount === 1 ? "" : "s"}`;
      if (!night.standings.length) {
        parts.push(`<p class="play-fact">${head}: no races were finished this night, so there is no winner.</p>`);
        continue;
      }
      const rows = night.standings.map((row, index) => `<tr><td>${index + 1}</td><td>${escapeHtml(row.name || "")}</td><td>${escapeHtml(String(row.points))}</td><td>${escapeHtml(String(row.wins))}</td><td>${escapeHtml(String(row.races))}</td></tr>`).join("");
      parts.push(`<div class="play-board-race"><p class="play-fact">${head}${night.winner ? ` · Winner: ${escapeHtml(night.winner)}` : ""}</p><table class="play-board-table"><thead><tr><th>Place</th><th>Racer</th><th>Points</th><th>Wins</th><th>Races</th></tr></thead><tbody>${rows}</tbody></table></div>`);
    }
  }
  return parts.join("");
}

function arenaBoardFullHtml(board) {
  const view = PlayLib.arenaBoardView(board);
  if (view.empty) return `${emptyStateHtml("No matches yet. The first finished match writes the first line here.", "", "compact")}`;
  const parts = [];
  for (const mode of view.modes) {
    const rows = mode.players.map((player, index) => `<tr><td>${index + 1}</td><td>${escapeHtml(player.name)}</td><td>${escapeHtml(String(player.matches))}</td><td>${escapeHtml(String(player.wins))}</td><td>${escapeHtml(String(player.frags))}</td><td>${escapeHtml(String(player.deaths))}</td><td>${escapeHtml(player.kd.toFixed(2))}</td><td>${escapeHtml(PlayLib.formatPlaytime(player.playtime))}</td></tr>`).join("");
    parts.push(`<h3>${escapeHtml(mode.mode.toUpperCase())}</h3><table class="play-board-table"><thead><tr><th>Place</th><th>Player</th><th>Matches</th><th>Wins</th><th>Frags</th><th>Deaths</th><th>K/D</th><th>Time</th></tr></thead><tbody>${rows}</tbody></table>`);
  }
  if (view.matches.length) {
    const match = view.matches[view.matches.length - 1];
    const rows = match.players.map((player) => `<tr><td>${escapeHtml(player.name || "")}</td><td>${escapeHtml(String(player.frags))}</td><td>${escapeHtml(String(player.deaths))}</td></tr>`).join("");
    parts.push(`<h3>The latest match</h3><p class="play-fact">${escapeHtml(match.gametype.toUpperCase())} on ${escapeHtml(match.map)} · ${escapeHtml(PlayLib.formatClock(match.runtime))} long</p><table class="play-board-table"><thead><tr><th>Player</th><th>Frags</th><th>Deaths</th></tr></thead><tbody>${rows}</tbody></table>`);
  }
  return parts.join("");
}

function kartBoardHtml() {
  if (!playState.kart) return "";
  return kartBoardFullHtml(playState.kart.board);
}

function renderKartPage() {
  return `<p class="hint"><a href="#/games">&larr; Play</a></p>
    <header class="module-head"><div><h1 class="page-title">Macksie Kart</h1><p class="page-sub">Macksie's own kart racing. The host shares an address and a join word with friends. There is no public server list.</p></div></header>
    <section class="play-section"><h2>The session, as it stands</h2><div id="kart-facts">${kartFactsHtml()}</div></section>
    <section class="play-section"><h2>Host</h2>
      <div class="bp-dialog-actions">
        <button type="button" class="bp-primary" id="kart-host-session">HOST A SESSION</button>
        <button type="button" id="kart-host-night">HOST A RACE NIGHT</button>
        <button type="button" id="kart-stop">STOP THE SESSION</button>
        <button type="button" id="kart-night-end">END THE RACE NIGHT</button>
      </div>
      <p class="hint">Stop and End both close the server and write the results to the board below.</p>
      <p id="kart-host-status" class="hint">${escapeHtml(playState.kartStatus || "")}</p>
    </section>
    <section class="play-section"><h2>Join</h2>
      <label class="play-field"><span>THE HOST'S ADDRESS</span><input id="kart-join-address" type="text" autocomplete="off" placeholder="192.168.1.138" /></label>
      <label class="play-field"><span>THE SESSION WORD</span><input id="kart-join-word" type="text" autocomplete="off" placeholder="The word on the host's page" /></label>
      <div class="bp-dialog-actions"><button type="button" class="bp-primary" id="kart-join-go">JOIN THE RACE</button></div>
      <p id="kart-join-status" class="hint"></p>
    </section>
    <section class="play-section"><h2>The board</h2><div id="kart-board">${kartBoardHtml()}</div></section>`;
}

async function kartLoadSession() {
  const fixture = playFixture();
  if (fixture) {
    playState.kart = { noteText: fixture.kartNote || null, board: fixture.board || null, kartHome: "the fixture desk" };
  } else {
    try {
      const session = await dp0Invoke("kart_session", {});
      if (!session) throw new Error("Kart's machinery is only available in the Macksie desktop app.");
      playState.kart = { noteText: session.note_text, board: session.board, kartHome: session.kart_home };
    } catch (error) {
      playState.kart = { noteText: null, board: null, kartHome: null };
      playState.kartStatus = playCleanError(error);
    }
  }
  const factsEl = document.getElementById("kart-facts");
  if (factsEl) factsEl.innerHTML = kartFactsHtml();
  const boardEl = document.getElementById("kart-board");
  if (boardEl) boardEl.innerHTML = kartBoardHtml();
  const nightEl = document.getElementById("night-kart");
  if (nightEl) nightEl.innerHTML = nightKartHtml();
  if (typeof dp0AfterRender === "function") dp0AfterRender(currentPage());
}

async function kartHost(mode) {
  const statusEl = document.getElementById("kart-host-status");
  if (statusEl) statusEl.textContent = mode === "night" ? "Starting the race night…" : "Starting the session…";
  try {
    if (playFixture()) throw new Error("The fixture desk does not host real races.");
    const words = await dp0Invoke("kart_host", { mode });
    playState.kartStatus = words || "The session stands. Its facts are above.";
  } catch (error) {
    playState.kartStatus = playCleanError(error);
  }
  if (statusEl) statusEl.textContent = playState.kartStatus;
  kartLoadSession();
}

async function kartJoin() {
  const statusEl = document.getElementById("kart-join-status");
  const address = document.getElementById("kart-join-address")?.value || "";
  const word = document.getElementById("kart-join-word")?.value || "";
  const request = PlayLib.kartJoinRequest(address, word);
  if (!request.ok) {
    if (statusEl) statusEl.textContent = request.reason;
    return;
  }
  if (statusEl) statusEl.textContent = `Joining ${request.connectNow}…`;
  try {
    if (playFixture()) throw new Error("The fixture desk does not join real races.");
    await dp0Invoke("kart_join", { address: request.connectNow, password: request.serverPassword });
    if (statusEl) statusEl.textContent = `SuperTuxKart is opening at ${request.connectNow}. Pick a track in the lobby.`;
  } catch (error) {
    if (statusEl) statusEl.textContent = playCleanError(error);
  }
}

async function kartClose(mode) {
  const statusEl = document.getElementById("kart-host-status");
  if (statusEl) statusEl.textContent = mode === "night-end" ? "Closing the night and writing its card…" : "Stopping the session and updating the board…";
  try {
    if (playFixture()) throw new Error("The fixture desk does not close real sessions.");
    const words = await dp0Invoke("kart_close", { mode });
    playState.kartStatus = words || "Closed. The board below holds the results.";
  } catch (error) {
    playState.kartStatus = playCleanError(error);
  }
  if (statusEl) statusEl.textContent = playState.kartStatus;
  kartLoadSession();
}

/* ---------------- Macksie Clash's citizen page (DP4) ---------------- */

function arenaFactsHtml() {
  if (!playState.arena) return `<p class="hint">Reading the session note&hellip;</p>`;
  const facts = PlayLib.arenaSessionFacts(playState.arena.noteText);
  if (!playState.arena.arenaHome) {
    return `<p class="hint">Macksie Clash's folder does not stand on this desk, so there is no session note to read and nothing to host from here.</p>`;
  }
  if (!facts.hosting) {
    return `<p class="play-ready">Nobody is hosting right now. Host a session below, and the facts a joiner needs will stand here.</p>`;
  }
  const rows = [
    ["Join at", facts.address],
    facts.tailnetAddress ? ["Over the tailnet", facts.tailnetAddress] : null,
    ["What is running", "A session"],
    facts.map ? ["Map", facts.map] : null,
    facts.started ? ["Started", facts.started] : null,
  ].filter(Boolean);
  return `<dl class="play-facts">${rows.map(([k, v]) => `<div><dt>${escapeHtml(k)}</dt><dd>${escapeHtml(v || "")}</dd></div>`).join("")}</dl>
    <p class="hint">There is no session word for this game. The server is not listed in any public list, and it runs only while a session is hosted: this note is the invitation. The note also syncs to the other desk on its own.</p>`;
}

function arenaBoardHtml() {
  if (!playState.arena) return "";
  return arenaBoardFullHtml(playState.arena.board);
}

function renderArenaPage() {
  return `<p class="hint"><a href="#/games">&larr; Play</a></p>
    <header class="module-head"><div><h1 class="page-title">Macksie Clash</h1><p class="page-sub">Host or join Macksie's arena game and see the board. Joining needs only the address below.</p></div></header>
    <section class="play-section"><h2>The session, as it stands</h2><div id="arena-facts">${arenaFactsHtml()}</div></section>
    <section class="play-section"><h2>Host</h2>
      <div class="bp-dialog-actions">
        <button type="button" class="bp-primary" id="arena-host">HOST A SESSION</button>
        <button type="button" id="arena-stop">STOP THE SESSION</button>
      </div>
      <p class="hint">Stop ends the server and writes the results to the board below.</p>
      <p id="arena-host-status" class="hint">${escapeHtml(playState.arenaStatus || "")}</p>
    </section>
    <section class="play-section"><h2>Join</h2>
      <p class="hint">Joining opens the game on this desk and connects it to the address in the session note above. There is no word to type for this game.</p>
      <div class="bp-dialog-actions"><button type="button" class="bp-primary" id="arena-join-go">JOIN THE MATCH</button></div>
      <p id="arena-join-status" class="hint"></p>
    </section>
    <section class="play-section"><h2>The board</h2><div id="arena-board">${arenaBoardHtml()}</div></section>`;
}

async function arenaLoadSession() {
  const fixture = playFixture();
  if (fixture) {
    playState.arena = { noteText: fixture.arenaNote || null, board: fixture.arenaBoard || null, arenaHome: "the fixture desk" };
  } else {
    try {
      const session = await dp0Invoke("arena_session", {});
      if (!session) throw new Error("The arena's machinery is only available in the Macksie desktop app.");
      playState.arena = { noteText: session.note_text, board: session.board, arenaHome: session.arena_home };
    } catch (error) {
      playState.arena = { noteText: null, board: null, arenaHome: null };
      playState.arenaStatus = playCleanError(error);
    }
  }
  const factsEl = document.getElementById("arena-facts");
  if (factsEl) factsEl.innerHTML = arenaFactsHtml();
  const boardEl = document.getElementById("arena-board");
  if (boardEl) boardEl.innerHTML = arenaBoardHtml();
  const nightEl = document.getElementById("night-arena");
  if (nightEl) nightEl.innerHTML = nightArenaHtml();
  if (typeof dp0AfterRender === "function") dp0AfterRender(currentPage());
}

async function arenaAct(mode, statusId) {
  const statusEl = document.getElementById(statusId || "arena-host-status");
  const opening = mode === "host" ? "Starting the session…" : mode === "stop" ? "Stopping the session and updating the board…" : "Opening the game…";
  if (statusEl) statusEl.textContent = opening;
  try {
    if (playFixture()) throw new Error("The fixture desk does not run real matches.");
    const words = await dp0Invoke("arena_act", { mode });
    playState.arenaStatus = words || "Done. The facts above are as they stand now.";
  } catch (error) {
    playState.arenaStatus = playCleanError(error);
  }
  if (statusEl) statusEl.textContent = playState.arenaStatus;
  arenaLoadSession();
}

/* ---------------- the Boards room (DP4) ---------------- */

function renderBoardPage() {
  return `<p class="hint"><a href="#/games">&larr; Play</a></p>
    <header class="module-head"><div><span class="eyebrow">PLAY: THE BOARDS</span><h1 class="page-title">The Boards</h1><p class="page-sub">This room shows every race and match the two kingdom games have recorded. The game servers write the results; this room only reads them.</p></div></header>
    <div class="bp-dialog-actions"><button type="button" id="board-refresh">READ THE BOARDS AGAIN</button></div>
    <p class="hint">The boards are read again each time you come back to this room, and when you press the button.</p>
    <section class="play-section"><h2>Macksie Kart</h2><div id="kart-board">${kartBoardHtml()}</div></section>
    <section class="play-section"><h2>Macksie Clash</h2><div id="arena-board">${arenaBoardHtml()}</div></section>`;
}

/* ---------------- Game Night (DP4) ---------------- */

function nightKartHtml() {
  if (!playState.kart) return `<p class="hint">Reading the Kart session note&hellip;</p>`;
  const facts = PlayLib.kartSessionFacts(playState.kart.noteText);
  if (!facts.hosting) return `<p class="play-ready">Macksie Kart: nobody is hosting right now.</p>`;
  return `<p class="play-ready">Macksie Kart is served by this desk. Join at ${escapeHtml(facts.address)}${facts.tailnetAddress ? ` (tailnet ${escapeHtml(facts.tailnetAddress)})` : ""} with the session word ${escapeHtml(facts.password || "")}${facts.mode === "night" ? `: a race night${facts.night ? ` (${escapeHtml(facts.night)})` : ""}` : ""}.</p>`;
}

function nightArenaHtml() {
  if (!playState.arena) return `<p class="hint">Reading the Clash session note&hellip;</p>`;
  const facts = PlayLib.arenaSessionFacts(playState.arena.noteText);
  if (!facts.hosting) return `<p class="play-ready">Macksie Clash: nobody is hosting right now.</p>`;
  return `<p class="play-ready">Macksie Clash is served by this desk. Join at ${escapeHtml(facts.address)}${facts.tailnetAddress ? ` (tailnet ${escapeHtml(facts.tailnetAddress)})` : ""}. This game has no session word.</p>`;
}

function renderNightPage() {
  return `<p class="hint"><a href="#/games">&larr; Play</a></p>
    <header class="module-head"><div><span class="eyebrow">PLAY: GAME NIGHT</span><h1 class="page-title">Game Night</h1><p class="page-sub">This page starts a game night on both kingdom games, shows the facts a joiner needs, and shows the boards between rounds.</p></div></header>
    <section class="play-section"><h2>The night</h2>
      <div class="bp-dialog-actions">
        <button type="button" class="bp-primary" id="night-start">START THE NIGHT</button>
        <button type="button" id="night-refresh">READ THE BOARDS AGAIN</button>
        <button type="button" id="night-end">END THE NIGHT</button>
      </div>
      <p class="hint">Start runs a Kart race night and a Clash session on this desk. End closes both and writes the results to the boards. The boards below are read again when this page comes back into view, and when you press the button: they change only when a race or match has finished and been written down.</p>
      <p id="night-status" class="hint">${escapeHtml(playState.nightStatus || "")}</p>
    </section>
    <section class="play-section"><h2>Who is serving</h2>
      <div id="night-kart">${nightKartHtml()}</div>
      <div id="night-arena">${nightArenaHtml()}</div>
    </section>
    <section class="play-section"><h2>The Kart board</h2><div id="kart-board">${kartBoardHtml()}</div></section>
    <section class="play-section"><h2>The Clash board</h2><div id="arena-board">${arenaBoardHtml()}</div></section>`;
}

async function nightStart() {
  const statusEl = document.getElementById("night-status");
  if (statusEl) statusEl.textContent = "Starting the night: the Kart race night first, then the Clash session…";
  const words = [];
  try {
    if (playFixture()) throw new Error("The fixture desk does not run a real night.");
    words.push(await dp0Invoke("kart_host", { mode: "night" }));
  } catch (error) {
    words.push(`Kart: ${playCleanError(error)}`);
  }
  try {
    if (playFixture()) throw new Error("The fixture desk does not run a real night.");
    words.push(await dp0Invoke("arena_act", { mode: "host" }));
  } catch (error) {
    words.push(`Clash: ${playCleanError(error)}`);
  }
  playState.nightStatus = words.filter(Boolean).join(" ");
  if (statusEl) statusEl.textContent = playState.nightStatus;
  kartLoadSession();
  arenaLoadSession();
}

async function nightEnd() {
  const statusEl = document.getElementById("night-status");
  if (statusEl) statusEl.textContent = "Ending the night: closing the Kart night, then the Clash session…";
  const words = [];
  try {
    if (playFixture()) throw new Error("The fixture desk does not end a real night.");
    words.push(await dp0Invoke("kart_close", { mode: "night-end" }));
  } catch (error) {
    words.push(`Kart: ${playCleanError(error)}`);
  }
  try {
    if (playFixture()) throw new Error("The fixture desk does not end a real night.");
    words.push(await dp0Invoke("arena_act", { mode: "stop" }));
  } catch (error) {
    words.push(`Clash: ${playCleanError(error)}`);
  }
  playState.nightStatus = words.filter(Boolean).join(" ");
  if (statusEl) statusEl.textContent = playState.nightStatus;
  kartLoadSession();
  arenaLoadSession();
}

/** Re-read both kingdom stores and repaint whichever kingdom
 *  surface is standing. Called by the named refresh acts, and when
 *  the window comes back into view on a kingdom page — the boards
 *  update themselves as results land, with no claim of more. */
async function kingdomRefresh() {
  await kartLoadSession();
  await arenaLoadSession();
  const route = currentPage();
  if (route === "games/night") {
    const kartEl = document.getElementById("night-kart");
    if (kartEl) kartEl.innerHTML = nightKartHtml();
    const arenaEl = document.getElementById("night-arena");
    if (arenaEl) arenaEl.innerHTML = nightArenaHtml();
  }
  if (typeof dp0AfterRender === "function") dp0AfterRender(route);
}

let kingdomFocusHooked = false;
function hookKingdomFocusRefresh() {
  if (kingdomFocusHooked) return;
  kingdomFocusHooked = true;
  const maybeRefresh = () => {
    const route = currentPage();
    if (route === "games/kart" || route === "games/arena" || route === "games/board" || route === "games/night") kingdomRefresh();
  };
  window.addEventListener("focus", maybeRefresh);
  document.addEventListener("visibilitychange", () => { if (!document.hidden) maybeRefresh(); });
}

/* ---------------- room plumbing ---------------- */

function renderPlay(route) {
  if (route === "games") return renderPlayHome();
  if (route === "games/arcade") return renderPlayArcade();
  if (route === "games/online") return renderPlayOnline();
  if (route === "games/saves") return renderPlaySaves();
  if (route === "games/kart") return renderKartPage();
  if (route === "games/arena") return renderArenaPage();
  if (route === "games/board") return renderBoardPage();
  if (route === "games/night") return renderNightPage();
  if (route.startsWith("games/shelf/")) return renderPlayShelf(decodeURIComponent(route.slice("games/shelf/".length)));
  if (route.startsWith("games/game/")) return renderPlayGame(decodeURIComponent(route.slice("games/game/".length)));
  return renderPlayHome();
}

function refreshPlay() {
  const route = currentPage();
  if (!(route === "games" || route.startsWith("games/"))) return;
  const el = document.getElementById("page");
  if (!el) return;
  const query = document.getElementById("play-search")?.value || "";
  el.innerHTML = renderPlay(route);
  bindPlay(route, true);
  if (query && route === "games") {
    const input = document.getElementById("play-search");
    if (input) { input.value = query; renderPlaySearchResults(); }
  }
  hydratePlayMedia();
  if (typeof dp0AfterRender === "function") dp0AfterRender(route);
}

function renderPlaySearchResults() {
  const resultsEl = document.getElementById("play-search-results");
  const countEl = document.getElementById("play-search-count");
  const query = document.getElementById("play-search")?.value || "";
  if (!resultsEl) return;
  if (!query.trim()) {
    resultsEl.innerHTML = "";
    if (countEl) countEl.textContent = "";
    return;
  }
  const shelves = [...playState.shelves.values()];
  const hits = PlayLib.searchLibrary(shelves, query);
  if (countEl) countEl.textContent = `${hits.length} found`;
  resultsEl.innerHTML = hits.length
    ? `<div class="play-grid">${hits.slice(0, 60).map(({ entry, shelf }) => playTile(entry, shelf)).join("")}</div>`
    : emptyHintHtml(`Nothing on your shelves answers to &ldquo;${escapeHtml(query.trim())}&rdquo;.`);
  hydratePlayMedia();
  if (typeof dp0AfterRender === "function") dp0AfterRender(currentPage());
}

/** Fetch art for the tiles standing on the page, through the member
 *  session's binary road. A tile whose art does not come back keeps
 *  its honest named face. */
function hydratePlayMedia() {
  const fixture = playFixture();
  document.querySelectorAll("[data-media-id]").forEach((holder) => {
    const entryId = holder.getAttribute("data-media-id");
    if (!entryId || holder.dataset.mediaDone) return;
    holder.dataset.mediaDone = "1";
    if (fixture) return;
    if (playMediaCache.has(entryId)) {
      holder.innerHTML = `<img class="play-art-img" alt="" src="${playMediaCache.get(entryId)}" />`;
      return;
    }
    const token = dp0.session ? dp0.session.accessToken() : null;
    if (!token) return;
    const artRequest = dp0Invoke("session_binary_request", { method: "GET", path: PlayLib.mediaPath(entryId), body: null, token });
    if (!artRequest) return; // no shell here — the named tile stands
    artRequest
      .then((response) => {
        if (!response || !Array.isArray(response.bytes)) return;
        const url = URL.createObjectURL(new Blob([new Uint8Array(response.bytes)], { type: response.content_type || "image/png" }));
        playMediaCache.set(entryId, url);
        holder.innerHTML = `<img class="play-art-img" alt="" src="${url}" />`;
      })
      .catch(() => { /* the named tile stands — no art is an honest face */ });
  });
}

async function playLaunch(entryId, button) {
  const statusEl = document.getElementById("play-launch-status");
  const entry = (findPlayEntry(entryId) || {}).entry;
  if (entry && entry.isDim) {
    playState.launchStatus = entry.dimReason;
    if (statusEl) statusEl.textContent = entry.dimReason;
    return;
  }
  playState.launchStatus = "Launching…";
  if (statusEl) statusEl.textContent = playState.launchStatus;
  if (button) button.disabled = true;
  try {
    const request = PlayLib.launchRequest(entryId);
    const answer = await playRequest(request.method, request.path, request.body);
    playState.launchStatus = answer && answer.status === "launched"
      ? "Launched: the game is starting on this desk."
      : "The desk took the game.";
  } catch (error) {
    playState.launchStatus = playCleanError(error);
  }
  if (statusEl) statusEl.textContent = playState.launchStatus;
  if (button) button.disabled = false;
}

/* `repainted` is true when this bind follows a repaint that a load itself
 * asked for (refreshPlay). A load that FAILED must not be started again by
 * its own repaint: that answered a signed-out desk with an endless
 * load → fail → repaint → load chain that never gave the page a turn and
 * froze the whole shell. A fresh visit to the room still tries again. */
function bindPlay(route, repainted = false) {
  hydratePlayMedia();
  if (route === "games/saves") {
    bindSavesSection(repainted);
  } else if (route === "games/online") {
    if (!playState.systems && !playState.loading && !repainted) playLoadLibrary();
  } else if (route === "games") {
    bindPlayUpload();
    document.getElementById("play-search")?.addEventListener("input", renderPlaySearchResults);
    if (!playState.systems && !playState.loading && !repainted) playLoadLibrary();
    else if (playState.systems) renderPlaySearchResults();
  } else if (route.startsWith("games/shelf/")) {
    if (!repainted) playLoadShelf(decodeURIComponent(route.slice("games/shelf/".length)));
  } else if (route.startsWith("games/game/")) {
    const entryId = decodeURIComponent(route.slice("games/game/".length));
    const system = entryId.split("/")[0];
    if (!playState.shelves.has(system) && !repainted) playLoadShelf(system);
    document.getElementById("play-launch")?.addEventListener("click", (event) => playLaunch(entryId, event.currentTarget));
  } else if (route === "games/kart") {
    hookKingdomFocusRefresh();
    document.getElementById("kart-host-session")?.addEventListener("click", () => kartHost("host"));
    document.getElementById("kart-host-night")?.addEventListener("click", () => kartHost("night"));
    document.getElementById("kart-stop")?.addEventListener("click", () => kartClose("stop"));
    document.getElementById("kart-night-end")?.addEventListener("click", () => kartClose("night-end"));
    document.getElementById("kart-join-go")?.addEventListener("click", kartJoin);
    kartLoadSession();
  } else if (route === "games/arena") {
    hookKingdomFocusRefresh();
    document.getElementById("arena-host")?.addEventListener("click", () => arenaAct("host"));
    document.getElementById("arena-stop")?.addEventListener("click", () => arenaAct("stop"));
    document.getElementById("arena-join-go")?.addEventListener("click", () => arenaAct("join", "arena-join-status"));
    arenaLoadSession();
  } else if (route === "games/board") {
    hookKingdomFocusRefresh();
    document.getElementById("board-refresh")?.addEventListener("click", kingdomRefresh);
    kartLoadSession();
    arenaLoadSession();
  } else if (route === "games/night") {
    hookKingdomFocusRefresh();
    document.getElementById("night-start")?.addEventListener("click", nightStart);
    document.getElementById("night-refresh")?.addEventListener("click", kingdomRefresh);
    document.getElementById("night-end")?.addEventListener("click", nightEnd);
    kartLoadSession();
    arenaLoadSession();
  }
}

window.MacksieDP1 = {
  state: () => playState,
  request: playRequest,
  loadLibrary: playLoadLibrary,
  findEntry: findPlayEntry,
};

/* A foretold door: the sigil, the name, the one sentence, and two ways in
 * for someone who wants to build it. Nothing else — no fake feed, no empty
 * chrome pretending a room exists behind it.
 *
 * The "foretold" badge stays. A beautiful door that does not say it is
 * unbuilt is a lie told slowly, and this app does not tell those. */
function renderForetoldDoor(slug, name, sigil) {
  const { pitch, vision } = DOOR_PITCHES[slug];

  // CONTRIBUTE_URL is null until the public repository actually exists. The
  // only remote today is the self-hosted git on macksie-server, so a GitHub
  // link here would be a fabricated address that 404s for every visitor —
  // the precise failure the honest-state rule exists to prevent. Set the
  // constant once the repo is public and every foretold door gains a real
  // button; until then they say what is true.
  const contribute = CONTRIBUTE_URL
    ? `<a class="btn secondary" href="${escapeHtml(CONTRIBUTE_URL)}" target="_blank" rel="noreferrer">Help build this &rarr;</a>`
    : `<span class="foretold-soon">Help build this: the public repository opens when the app ships.</span>`;

  return `<section class="foretold-room">
      <div class="foretold-sigil" aria-hidden="true">${textGlyph(sigil)}</div>
      <h1 class="foretold-name">${escapeHtml(name)}</h1>
      <p class="foretold-pitch">${escapeHtml(pitch)}</p>
      <p class="foretold-state">This room is foretold. The backend is not yet built.</p>
      <div class="foretold-links">
        <a class="btn" href="${escapeHtml(vision)}" target="_blank" rel="noreferrer">Read the vision &rarr;</a>
        ${contribute}
      </div>
    </section>`;
}

/* Kingdom — the living world. Clicking the door spawns mock-bridge-client
 * as a child process and connects to the Keep via Bridge protocol. */
const kingdomState = { launching: false, pid: null, error: null };

function renderKingdom(slug, name, sigil) {
  const { pitch } = { pitch: "A living medieval-fantasy world built from Veloren, connected through Macksie." };
  const vision = "docs/MACKSIE_CANONICAL_VISION.md";

  let actionHtml;
  if (kingdomState.launching) {
    actionHtml = `<button class="btn" disabled><span class="loader-inline"></span> Launching Kingdom…</button>`;
  } else if (kingdomState.pid) {
    actionHtml = `<button class="btn secondary" disabled>Kingdom running (PID ${kingdomState.pid})</button>`;
  } else if (kingdomState.error) {
    actionHtml = `<button class="btn" onclick="launchKingdom()">Retry launch</button><p class="item-error">${escapeHtml(kingdomState.error)}</p>`;
  } else {
    actionHtml = `<button class="btn" onclick="launchKingdom()">Enter the Kingdom &rarr;</button>`;
  }

  return `<section class="kingdom-room">
      <div class="kingdom-sigil" aria-hidden="true">${textGlyph(sigil)}</div>
      <h1 class="kingdom-name">${escapeHtml(name)}</h1>
      <p class="kingdom-pitch">${escapeHtml(pitch)}</p>
      <div class="kingdom-action">${actionHtml}</div>
      <div class="kingdom-links">
        <a class="btn secondary" href="${escapeHtml(vision)}" target="_blank" rel="noreferrer">Read the vision &rarr;</a>
      </div>
    </section>`;
}

async function launchKingdom() {
  kingdomState.launching = true;
  kingdomState.error = null;
  render();

  try {
    const pid = await shellInvoke("launch_kingdom");
    kingdomState.launching = false;
    kingdomState.pid = pid;
    render();
    toast("Kingdom", `Launched with PID ${pid}`, "ok");
  } catch (error) {
    kingdomState.launching = false;
    kingdomState.error = error.message || String(error);
    render();
    toast("Kingdom", kingdomState.error, "bad");
  }
}

/* ------------------------------------------------------------------ *
 *  Plaza — the public forum. Topics → posts → threaded comments, all
 *  served from the Keep at /api/v1/plaza/* and rendered without any
 *  ranking, recommendation, or attention-maximising chrome.
 * ------------------------------------------------------------------ */

const plazaState = {
  view: "list",          // "list" | "topic" | "post"
  topicId: null,
  postId: null,
  topics: null,
  posts: null,
  comments: null,
  error: null,
  wall: null,            // FacesLib.plazaWallView
  wallError: null,
  wallLoading: false,
  wallPanels: {},
};
const plazaMediaCache = new Map(); // wall id -> object URL

/** The picture wall section of the Plaza face: the owner's
 *  published pictures, served as the stripped copies the
 *  Core keeps for the wall — never the library originals. */
function renderPlazaWallSection() {
  const intro = (FacesLib && FacesLib.PLAZA_INTRO) || "The owner's public picture wall inside this house's Macksie world: the node's members can see these pictures here; they are not on the open internet.";
  const emptyWords = (FacesLib && FacesLib.PLAZA_EMPTY_WORDS) || "No pictures on the Plaza yet. Pictures the owner puts up from Photos will stand here.";
  let body = "";
  if (plazaState.wallError) {
    body = `<div class="banner bad">${escapeHtml(plazaState.wallError)}</div>`;
  } else if (!plazaState.wall) {
    body = `<p class="plaza-wall-loading">Fetching the picture wall&hellip;</p>`;
  } else if (plazaState.wall.items.length === 0) {
    body = `${emptyStateHtml(emptyWords, "", "compact")}`;
  } else {
    body = `<div class="portrait-grid">${plazaState.wall.items.map((item) => `
        <div class="portrait-frame">
          <div class="lib-thumb" data-plaza-thumb="${escapeHtml(item.id)}"><span class="lib-thumb-name">${escapeHtml(item.name)}</span></div>
          <div class="portrait-frame-label">${escapeHtml(item.name)} · ${formatBytes(item.size)} · put up by ${escapeHtml(item.by)}</div>
          <div class="item-actions"><button class="btn small" data-thread-open="wall:${escapeHtml(item.id)}" data-surface="library" data-first="${escapeHtml(item.id)}" data-second="">Comments</button></div>
          ${threadPanelHtml(plazaState.wallPanels[`wall:${item.id}`], `wall:${item.id}`, "library", item.id, "")}
        </div>`).join("")}
      </div>`;
  }
  return `<section class="plaza-section" aria-label="Plaza picture wall">
    <h2 class="section-title">Picture wall${plazaState.wall ? ` <span class="count">${plazaState.wall.total}</span>` : ""}</h2>
    <p class="page-sub">${escapeHtml(intro)}</p>
    ${body}
  </section>`;
}

/** Fetch wall picture bytes (the stripped copies) for the
 *  thumbnails standing on the Plaza face, through the member
 *  session's binary road — the Library face's own pattern. */
function hydratePlazaWallMedia() {
  document.querySelectorAll("[data-plaza-thumb]").forEach((holder) => {
    const id = holder.getAttribute("data-plaza-thumb");
    if (!id || holder.dataset.plazaDone) return;
    holder.dataset.plazaDone = "1";
    if (plazaMediaCache.has(id)) {
      holder.innerHTML = `<img class="lib-thumb-img" alt="" src="${plazaMediaCache.get(id)}" />`;
      return;
    }
    const token = dp0.session ? dp0.session.accessToken() : null;
    if (!token) return;
    const plazaRequest = dp0Invoke("session_binary_request", { method: "GET", path: FacesLib.plazaBytesPath(id), body: null, token });
    if (!plazaRequest) return; // no shell here — the named frame stands
    plazaRequest
      .then((response) => {
        if (!response || !Array.isArray(response.bytes)) return;
        const url = URL.createObjectURL(new Blob([new Uint8Array(response.bytes)], { type: response.content_type || "image/jpeg" }));
        plazaMediaCache.set(id, url);
        holder.innerHTML = `<img class="lib-thumb-img" alt="" src="${url}" />`;
      })
      .catch(() => { /* the named frame stands */ });
  });
}

async function loadPlazaWall() {
  if (plazaState.wallLoading) return;
  plazaState.wallLoading = true;
  try {
    plazaState.wall = await dp0Faces().libraryPlaza();
    plazaState.wallError = null;
  } catch (error) {
    plazaState.wallError = playCleanError(error);
  }
  plazaState.wallLoading = false;
  const route = currentPage();
  if (route === "ward/plaza") render();
}

function renderPlaza() {
  const [, , subtitle, sigil] = WARDS.find(([c]) => c === "plaza");
  const [label, tone, evidence] = wardState("plaza");
  const head = `<header class="module-head"><div><span class="eyebrow">MACKSIE / PLAZA</span><h1 class="page-title ward-title">Plaza</h1><p class="page-sub">${escapeHtml(subtitle)}</p></div><span class="badge ${tone}">${label}</span></header>${renderCoreBanner()}`;
  if (state.errors.health) {
    return `${head}<div class="banner bad"><strong>Plaza is unreachable.</strong> The Keep is not answering on 127.0.0.1:7331.</div>`;
  }
  if (plazaState.error) {
    return `${head}${roomErrorHtml(plazaState.error)}<a class="btn" href="#/ward/plaza" onclick="plazaState.view='list';plazaState.error=null;">Back to topics</a>`;
  }
  let body = "";
  if (plazaState.view === "list") body = renderPlazaTopics();
  else if (plazaState.view === "topic") body = renderPlazaTopic();
  else if (plazaState.view === "post") body = renderPlazaPost();

  const topics = plazaState.topics || [];
  const topicOptions = topics.map((t) => `<option value="${escapeHtml(t.topic_id)}">${escapeHtml(t.name)}</option>`).join("");
  const composePanel = `
    <div class="plaza-compose">
      <button class="btn plaza-compose-toggle" id="plaza-compose-toggle"><svg class="plaza-compose-mark" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M2 14l.8-3.4L11 2.4a1.4 1.4 0 0 1 2 0l.6.6a1.4 1.4 0 0 1 0 2L5.4 13.2 2 14z" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"/></svg>New Post</button>
      <div class="plaza-compose-panel" id="plaza-compose-panel">
        <div class="card plaza-form-card">
          <h3>Compose a post</h3>
          <div class="form-row">
            <label for="plaza-compose-topic">Topic</label>
            <select id="plaza-compose-topic">
              <option value="">Select a topic</option>
              ${topicOptions}
              <option value="__new__">＋ New Topic</option>
            </select>
          </div>
          <div class="plaza-compose-new-topic" id="plaza-compose-new-topic">
            <div class="form-row">
              <label for="plaza-compose-topic-name">Topic name</label>
              <input id="plaza-compose-topic-name" type="text" placeholder="The Hearth" />
            </div>
            <div class="form-row">
              <label for="plaza-compose-topic-rules">Rules (optional)</label>
              <textarea id="plaza-compose-topic-rules" rows="2" placeholder="Be honest. Be kind."></textarea>
            </div>
          </div>
          <div class="form-row">
            <label for="plaza-compose-body">Post</label>
            <textarea id="plaza-compose-body" rows="4" placeholder="What is on your mind?"></textarea>
          </div>
          <button class="btn primary" id="plaza-compose-submit">Post</button>
          <div class="form-note" id="plaza-compose-note"></div>
        </div>
      </div>
    </div>`;

  return `${head}${renderPlazaWallSection()}${composePanel}<nav class="plaza-crumbs">${plazaCrumbs()}</nav><p class="hint plaza-apps">Also on the Plaza: <a href="#/tally">Tally: polls</a> · <a href="#/proof">Proof: fact-checking</a></p>${body}`;
}

function plazaCrumbs() {
  const parts = [`<a href="#" data-plaza-nav="list">Topics</a>`];
  if (plazaState.view !== "list") {
    const t = (plazaState.topics || []).find((x) => x.topic_id === plazaState.topicId);
    parts.push(`<span>›</span><a href="#" data-plaza-nav="topic" data-id="${escapeHtml(plazaState.topicId)}">${escapeHtml(t?.name || "Topic")}</a>`);
  }
  if (plazaState.view === "post") {
    const p = (plazaState.posts || []).find((x) => x.post_id === plazaState.postId);
    parts.push(`<span>›</span><span>${escapeHtml(short(p?.post_id, 10))}</span>`);
  }
  return parts.join("");
}

function renderPlazaTopics() {
  const topics = plazaState.topics;
  const list = topics == null
    ? `<div class="loader">Loading topics…</div>`
    : topics.length === 0
      ? `${emptyStateHtml("No topics yet. Open one below.", "", "compact")}`
      : `<div class="plaza-topic-list">` + topics.map((t) => `
          <button class="plaza-topic-card" data-plaza-nav="topic" data-id="${escapeHtml(t.topic_id)}">
            <div class="plaza-topic-head"><strong>${escapeHtml(t.name)}</strong><span class="badge neutral">${escapeHtml(String(t.post_count ?? ""))}</span></div>
            <div class="plaza-topic-meta">founded by ${escapeHtml((t.founder_identity || "").split(".")[0] || "?")} · ${toLocal(t.created_at_unix)}</div>
            ${t.rules ? `<div class="plaza-topic-rules">${escapeHtml(t.rules)}</div>` : ""}
          </button>`).join("") + `</div>`;
  return `<section class="plaza-section">
    <h2 class="section-title">Topics ${topics ? `<span class="count">${topics.length}</span>` : ""}</h2>
    ${list}
    <div class="card plaza-form-card">
      <h3>Open a new topic</h3>
      <div class="form-row"><label for="plaza-topic-name">Name</label><input id="plaza-topic-name" type="text" placeholder="The Hearth" /></div>
      <div class="form-row"><label for="plaza-topic-rules">Rules (optional)</label><textarea id="plaza-topic-rules" rows="2" placeholder="Be honest. Be kind."></textarea></div>
      <button class="btn primary" id="plaza-create-topic">Open topic</button>
      <div class="form-note" id="plaza-topic-note"></div>
    </div>
  </section>`;
}

function renderPlazaTopic() {
  const posts = plazaState.posts;
  const topic = (plazaState.topics || []).find((t) => t.topic_id === plazaState.topicId);
  const list = posts == null
    ? `<div class="loader">Loading posts…</div>`
    : posts.length === 0
      ? `${emptyStateHtml("No posts in this topic yet.", "", "compact")}`
      : `<div class="plaza-post-list">` + posts.map((p) => `
          <button class="plaza-post-card" data-plaza-nav="post" data-id="${escapeHtml(p.post_id)}">
            <div class="plaza-post-head"><strong>${escapeHtml((p.author_identity || "").split(".")[0])}</strong><span class="plaza-post-date">${toLocal(p.created_at_unix)}</span></div>
            <div class="plaza-post-body">${escapeHtml(p.body)}</div>
            <div class="plaza-post-foot">post ${short(p.post_id, 8)}${p.comment_count != null ? ` · ${p.comment_count} comment${p.comment_count === 1 ? "" : "s"}` : ""}</div>
          </button>`).join("") + `</div>`;
  return `<section class="plaza-section">
    <h2 class="section-title">${escapeHtml(topic?.name || "Topic")}</h2>
    ${topic?.rules ? `<p class="plaza-rules-line">Rules: ${escapeHtml(topic.rules)}</p>` : ""}
    ${list}
    <div class="card plaza-form-card">
      <h3>Write a post</h3>
      <div class="form-row"><label for="plaza-post-body">Post</label><textarea id="plaza-post-body" rows="3" placeholder="What is on your mind?"></textarea></div>
      <button class="btn primary" id="plaza-create-post">Post</button>
      <div class="form-note" id="plaza-post-note"></div>
    </div>
  </section>`;
}

function renderPlazaPost() {
  const post = (plazaState.posts || []).find((p) => p.post_id === plazaState.postId);
  const comments = plazaState.comments || [];
  const byParent = new Map();
  comments.forEach((c) => {
    const k = c.parent_comment_id || "";
    if (!byParent.has(k)) byParent.set(k, []);
    byParent.get(k).push(c);
  });
  const tree = (parentId, depth) => {
    const kids = byParent.get(parentId) || [];
    if (kids.length === 0) return "";
    return `<ul class="plaza-comment-thread${depth ? "" : " plaza-comment-root"}">` + kids.map((c) => `
      <li class="plaza-comment" data-id="${escapeHtml(c.comment_id)}">
        <div class="plaza-comment-head"><strong>${escapeHtml((c.author_identity || "").split(".")[0])}</strong><span class="plaza-comment-date">${toLocal(c.created_at_unix)}</span></div>
        <div class="plaza-comment-body">${escapeHtml(c.body)}</div>
        <button class="btn small" data-plaza-reply="${escapeHtml(c.comment_id)}">Reply</button>
        ${tree(c.comment_id, depth + 1)}
      </li>`).join("") + `</ul>`;
  };
  const body = post == null
    ? `<div class="loader">Loading post…</div>`
    : `<article class="plaza-post-full">
        <div class="plaza-post-head"><strong>${escapeHtml((post.author_identity || "").split(".")[0])}</strong><span class="plaza-post-date">${toLocal(post.created_at_unix)}</span></div>
        <div class="plaza-post-body">${escapeHtml(post.body)}</div>
        <div class="plaza-post-foot">post ${short(post.post_id, 10)}</div>
      </article>
      <h2 class="section-title">Replies <span class="count">${comments.length}</span></h2>
      ${comments.length === 0 ? `${emptyStateHtml("No replies yet.", "", "compact")}` : tree("", 0)}
      <div class="card plaza-form-card">
        <h3 id="plaza-reply-title">Write a reply</h3>
        <div class="form-row"><label for="plaza-comment-body">Reply</label><textarea id="plaza-comment-body" rows="3" placeholder="Your reply…"></textarea></div>
        <input id="plaza-comment-parent" type="hidden" value="" />
        <button class="btn primary" id="plaza-create-comment">Reply</button>
        <div class="form-note" id="plaza-comment-note"></div>
      </div>`;
  return `<section class="plaza-section">${body}</section>`;
}

async function plazaGo(view, id) {
  plazaState.error = null;
  Object.assign(plazaState, { view, topicId: view === "topic" || view === "post" ? (plazaState.topicId || id) : null, postId: view === "post" ? id : null });
  try {
    if (view === "list") plazaState.topics = await apiGet("/plaza/topics");
    else if (view === "topic") plazaState.posts = await apiGet(`/plaza/topics/${encodeURIComponent(id)}/posts`);
    else if (view === "post") plazaState.comments = await apiGet(`/plaza/posts/${encodeURIComponent(id)}/comments`);
  } catch (err) {
    plazaState.error = err.message || String(err);
  }
  render();
}

/* ------------------------------------------------------------------ *
 *  Ivy — video sharing. Three formats (short / medium / long), a
 *  filter bar, an HTML5 player, and an upload panel. All served from
 *  the Keep at /api/v1/ivy/* and rendered with no algorithmic ranking
 *  or recommendation chrome.
 * ------------------------------------------------------------------ */

const ivyState = {
  view: "feed",          // "feed" | "creator" | "list" | "player"
  videoId: null,
  videoUrl: null,
  returnView: "list",
  filter: "all",         // "all" | "short" | "medium" | "long"
  uploading: false,
  error: null,
  // The feed (Run #3, Lane 1b): Following | Latest, newest first,
  // cursor paginated — the logic stands in ivy.js (MacksieIvy).
  feedKind: "following",
  feedItems: [],
  feedCursor: null,
  feedLoaded: false,
  feedLoading: false,
  feedError: null,
  feedIndex: 0,
  risen: new Set(),
  follows: [],
  commentsFor: null,
  comments: null,
  commentError: null,
  creatorPage: null,
  creatorError: null,
  // Browser autoplay rule, honestly kept: clips start muted and
  // the first pointer or key interaction unmutes the active clip.
  // No engagement tricks ride on this — it is the platform's rule.
  interacted: false,
  observer: null,
  wheelAt: 0,
  keysBound: false,
};

function formatDuration(seconds) {
  if (seconds == null) return "—";
  const s = Math.round(seconds);
  const m = Math.floor(s / 60);
  const r = s % 60;
  if (m === 0) return `0:${String(r).padStart(2, "0")}`;
  const h = Math.floor(m / 60);
  if (h === 0) return `${m}:${String(r).padStart(2, "0")}`;
  return `${h}:${String(m % 60).padStart(2, "0")}:${String(r).padStart(2, "0")}`;
}

function formatBadge(format) {
  const labels = { short: "SHORT", medium: "MEDIUM", long: "LONG" };
  const tones = { short: "info", medium: "warn", long: "ok" };
  return `<span class="badge ${tones[format] || "neutral"}">${escapeHtml(labels[format] || format)}</span>`;
}

function ivyFormatLabel(format) {
  const limits = { short: "≤30s", medium: "≤5m", long: "≤30m" };
  return limits[format] || "";
}

async function ivyPlayVideo(videoId) {
  if (ivyState.view !== "player") ivyState.returnView = ivyState.view;
  ivyState.view = "player";
  ivyState.videoId = videoId;
  ivyState.videoUrl = null;
  render();
  // Fetch the video bytes and create a blob URL for the <video> element.
  // This avoids cross-origin issues when the app runs from file://.
  try {
    const url = `${API}/ivy/videos/${encodeURIComponent(videoId)}/stream`;
    const resp = await fetch(url);
    if (!resp.ok) throw new Error(`HTTP ${resp.status}`);
    const blob = await resp.blob();
    ivyState.videoUrl = URL.createObjectURL(blob);
    render();
  } catch (err) {
    // Fall back to direct URL — works when the browser can reach Core.
    ivyState.videoUrl = `${API}/ivy/videos/${encodeURIComponent(videoId)}/stream`;
    render();
  }
}

function ivyClosePlayer() {
  const back = ivyState.returnView || "list";
  if (ivyState.videoUrl && ivyState.videoUrl.startsWith("blob:")) {
    URL.revokeObjectURL(ivyState.videoUrl);
  }
  ivyState.view = back;
  ivyState.videoId = null;
  ivyState.videoUrl = null;
  render();
}

function ivySetFilter(filter) {
  ivyState.filter = filter;
  render();
}
/* ------------------------------------------------------------------ *
 *  The Ivy feed (Run #3, Lane 1b): full-screen vertical clips,
 *  snap-scrolled, Following | Latest only — newest first, no
 *  ranking, no recommendation chrome. The pure logic (parsing,
 *  paging, Rise, preload, upload shaping) stands in ivy.js and is
 *  pinned by tests/ivy.test.js; this section is the road work:
 *  fetching, playing, and binding.
 * ------------------------------------------------------------------ */

function ivyLogic() {
  return window.MacksieIvy;
}

function ivyToken() {
  try {
    // dp0 is a top-level const: never a property of window.
    return typeof dp0 !== "undefined" && dp0.session ? dp0.session.accessToken() : null;
  } catch {
    return null;
  }
}

/* One JSON road, ridden through the Tauri bridge when it stands
 * (it carries the member session) and by fetch with the session
 * token in the plain browser face. A refusal keeps the Core's words. */
async function ivyApi(method, path, body) {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  if (invoke) {
    return invoke("core_request", { method, path: `/api/v1${path}`, body: body || null });
  }
  const token = ivyToken();
  const r = await fetch(`${API}${path}`, {
    method,
    headers: {
      "Content-Type": "application/json",
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
    body: body ? JSON.stringify(body) : undefined,
  });
  const text = await r.text();
  let data = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    throw new Error(`Invalid response from ${path}`);
  }
  if (!r.ok) {
    throw new Error(data?.error || `HTTP ${r.status}`);
  }
  return data;
}

async function ivyLoadFeed(reset) {
  const logic = ivyLogic();
  if (!logic || ivyState.feedLoading) return;
  if (reset) {
    ivyState.feedItems = [];
    ivyState.feedCursor = null;
    ivyState.feedLoaded = false;
    ivyState.feedIndex = 0;
  }
  if (ivyState.feedLoaded && !ivyState.feedCursor) return;
  ivyState.feedLoading = true;
  ivyState.feedError = null;
  try {
    const feed = logic.feedByKey(ivyState.feedKind);
    const usedCursor = ivyState.feedCursor;
    const query = `?limit=20${usedCursor ? `&cursor=${encodeURIComponent(usedCursor)}` : ""}`;
    const json = await ivyApi("GET", `${feed.path}${query}`);
    const page = logic.parseFeedPage(json);
    const holder = { items: ivyState.feedItems, nextCursor: ivyState.feedCursor };
    logic.appendPage(holder, page, usedCursor);
    ivyState.feedCursor = holder.nextCursor;
    ivyState.feedLoaded = true;
    if (!reset) {
      // Follows ride along once, for the creator pages' buttons.
      ivyApi("GET", "/ivy/follows")
        .then((json) => { ivyState.follows = logic.parseFollows(json); })
        .catch(() => {});
    }
  } catch (err) {
    ivyState.feedError = err.message || String(err);
  }
  ivyState.feedLoading = false;
  render();
}

function ivySetFeedKind(kind) {
  if (ivyState.feedKind === kind && ivyState.feedLoaded) return;
  ivyState.feedKind = kind;
  ivyState.commentsFor = null;
  ivyLoadFeed(true);
  render();
}

/* Warm the next clip's head: one Range ask, answered 206. The
 * bytes are let go — the <video> element asks again in its own
 * time; this proves the road and warms the way. Through the
 * bridge the whole stream road is the bridge's own; the prefetch
 * is a browser-face road only, and says so. */
async function ivyPrefetch(videoId) {
  const logic = ivyLogic();
  if (!logic || window.__TAURI_INTERNALS__?.invoke) return;
  const token = ivyToken();
  try {
    const r = await fetch(`${API}${logic.publicStreamPath(videoId)}`, {
      headers: {
        Range: logic.RANGE_HEADER,
        ...(token ? { Authorization: `Bearer ${token}` } : {}),
      },
    });
    if (r.body) await r.body.cancel();
  } catch {
    /* A cold next clip is a slower swipe, never an error. */
  }
}

/* Make `index` the living clip: play it (muted until the first
 * interaction — the browser's autoplay rule), pause the rest,
 * preload and prefetch the next one, and page in more near the end. */
function ivyActivate(index) {
  const logic = ivyLogic();
  if (!logic) return;
  ivyState.feedIndex = index;
  document.querySelectorAll(".ivy-slide-video").forEach((video) => {
    const slide = Number(video.closest(".ivy-slide")?.dataset.ivySlide || -1);
    if (slide === index) {
      video.muted = !ivyState.interacted;
      video.play().catch(() => {});
    } else {
      video.pause();
    }
  });
  const holder = { items: ivyState.feedItems, nextCursor: ivyState.feedCursor };
  const next = logic.prefetchTarget(ivyState.feedItems, index);
  if (next) ivyPrefetch(next.videoId);
  if (logic.shouldLoadMore(holder, index)) ivyLoadFeed(false);
}

function ivyGoToSlide(index) {
  const target = document.querySelector(`.ivy-slide[data-ivy-slide="${index}"]`);
  if (target) target.scrollIntoView({ behavior: "smooth", block: "start" });
}

async function ivyToggleRise(videoId) {
  const logic = ivyLogic();
  if (!logic) return;
  const holder = { items: ivyState.feedItems, nextCursor: ivyState.feedCursor };
  logic.optimisticRise(holder, ivyState.risen, videoId);
  render();
  try {
    const result = await ivyApi("POST", `/ivy/videos/${encodeURIComponent(videoId)}/like`, {});
    logic.applyLikeResult(holder, ivyState.risen, videoId, result);
  } catch (err) {
    toast("Ivy", err.message || String(err), "bad");
  }
  render();
}

async function ivyOpenComments(videoId) {
  ivyState.commentsFor = videoId;
  ivyState.comments = null;
  ivyState.commentError = null;
  render();
  try {
    const json = await ivyApi("GET", `/ivy/videos/${encodeURIComponent(videoId)}/comments`);
    ivyState.comments = (Array.isArray(json) ? json : [])
      .map((raw) => ivyLogic().commentView(raw))
      .filter(Boolean);
  } catch (err) {
    ivyState.commentError = err.message || String(err);
  }
  render();
}

function ivyCloseComments() {
  ivyState.commentsFor = null;
  ivyState.comments = null;
  render();
}

async function ivyPostComment() {
  const logic = ivyLogic();
  const draft = document.getElementById("ivy-comment-draft");
  const note = document.getElementById("ivy-comment-note");
  const body = draft?.value.trim();
  if (!body) { if (note) { note.className = "form-note err"; note.textContent = "Write a comment first: the comment box is empty."; } return; }
  if (!ivyState.commentsFor) return;
  try {
    const raw = await ivyApi(
      "POST",
      `/ivy/videos/${encodeURIComponent(ivyState.commentsFor)}/comments`,
      { body },
    );
    const comment = logic.commentView(raw);
    if (comment) ivyState.comments = [...(ivyState.comments || []), comment];
    const holder = { items: ivyState.feedItems, nextCursor: ivyState.feedCursor };
    logic.noteCommentPosted(holder, ivyState.commentsFor);
    render();
  } catch (err) {
    if (note) {
      note.className = "form-note err";
      note.textContent = err.message || String(err);
    }
  }
}

async function ivyOpenCreator(creator) {
  ivyState.view = "creator";
  ivyState.creatorPage = null;
  ivyState.creatorError = null;
  render();
  try {
    const json = await ivyApi("GET", `/ivy/creators/${encodeURIComponent(creator)}?limit=20`);
    ivyState.creatorPage = ivyLogic().parseCreatorPage(json);
    const followsJson = await ivyApi("GET", "/ivy/follows").catch(() => null);
    if (followsJson) ivyState.follows = ivyLogic().parseFollows(followsJson);
  } catch (err) {
    ivyState.creatorError = err.message || String(err);
  }
  render();
}

async function ivyToggleFollow() {
  const logic = ivyLogic();
  const page = ivyState.creatorPage;
  if (!logic || !page) return;
  const creator = page.creator;
  const following = logic.isFollowing(ivyState.follows, creator);
  try {
    const json = following
      ? await ivyApi("DELETE", `/ivy/follows/${encodeURIComponent(creator)}`)
      : await ivyApi("POST", "/ivy/follows", { creator });
    ivyState.follows = logic.parseFollows(json);
    page.followerCount += following ? -1 : 1;
  } catch (err) {
    toast("Ivy", err.message || String(err), "bad");
  }
  render();
}

/* Feed keyboard: Down/Up (or j/k) move one clip; space pauses. */
function ivyFeedKeys(event) {
  if (ivyState.view !== "feed") return;
  const tag = (event.target && event.target.tagName) || "";
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") return;
  ivyState.interacted = true;
  if (event.key === "ArrowDown" || event.key === "j") {
    event.preventDefault();
    ivyGoToSlide(Math.min(ivyState.feedIndex + 1, ivyState.feedItems.length - 1));
  } else if (event.key === "ArrowUp" || event.key === "k") {
    event.preventDefault();
    ivyGoToSlide(Math.max(ivyState.feedIndex - 1, 0));
  } else if (event.key === " ") {
    event.preventDefault();
    const video = document.querySelector(
      `.ivy-slide[data-ivy-slide="${ivyState.feedIndex}"] .ivy-slide-video`,
    );
    if (video) {
      if (video.paused) { video.muted = false; video.play().catch(() => {}); }
      else video.pause();
    }
  }
}

/* Observe the slides: the one standing mostly in view is the one
 * that plays. Rebuilt on every render, as the DOM is. */
function ivySetupFeed() {
  if (!ivyState.keysBound) {
    document.addEventListener("keydown", ivyFeedKeys);
    ivyState.keysBound = true;
  }
  // A failed load stands as the Retry state; its own repaint must not restart it.
  if (ivyLogic()?.shouldAutoLoadFeed(ivyState)) ivyLoadFeed(true);
  const feedEl = document.getElementById("ivy-feed");
  if (!feedEl) return;
  if (ivyState.observer) ivyState.observer.disconnect();
  ivyState.observer = new IntersectionObserver((entries) => {
    for (const entry of entries) {
      if (entry.isIntersecting && entry.intersectionRatio >= 0.6) {
        ivyActivate(Number(entry.target.dataset.ivySlide || 0));
      }
    }
  }, { root: feedEl, threshold: [0.6] });
  feedEl.querySelectorAll(".ivy-slide").forEach((slide) => ivyState.observer.observe(slide));
  feedEl.addEventListener("wheel", (event) => {
    event.preventDefault();
    const now = Date.now();
    if (now - ivyState.wheelAt < 450) return;
    ivyState.wheelAt = now;
    ivyState.interacted = true;
    if (event.deltaY > 0) {
      ivyGoToSlide(Math.min(ivyState.feedIndex + 1, ivyState.feedItems.length - 1));
    } else if (event.deltaY < 0) {
      ivyGoToSlide(Math.max(ivyState.feedIndex - 1, 0));
    }
  }, { passive: false });
  ivyActivate(ivyState.feedIndex);
}


async function ivyUpload() {
  const note = document.getElementById("ivy-upload-note");
  const titleEl = document.getElementById("ivy-upload-title");
  const descEl = document.getElementById("ivy-upload-desc");
  const durationEl = document.getElementById("ivy-upload-duration");
  const fileEl = document.getElementById("ivy-upload-file");
  const audienceEl = document.getElementById("ivy-upload-audience");
  const rightsEl = document.getElementById("ivy-upload-rights");
  const coverEl = document.getElementById("ivy-upload-cover");

  const title = titleEl?.value.trim();
  const description = descEl?.value.trim() || "";
  const duration = parseInt(durationEl?.value, 10);
  const file = fileEl?.files?.[0];
  const audience = audienceEl?.value || "private";
  const rightsAttested = Boolean(rightsEl?.checked);
  const cover = coverEl?.files?.[0] || null;

  const logic = ivyLogic();
  const problem = logic
    ? logic.uploadProblem({
        title, fileName: file?.name || "", fileBytes: file?.size || 0,
        durationSeconds: duration, audience, rightsAttested,
      })
    : (!file ? "Choose a video file." : null);
  if (problem) { note.className = "form-note err"; note.textContent = problem; return; }

  ivyState.uploading = true;
  note.className = "form-note";
  note.textContent = "Encoding and uploading…";

  try {
    const base64 = await readAsBase64(file);
    // A file too big for the app to hold as text reads back empty.
    if (file.size > 0 && !base64) throw new Error("This video is too big for the app to send. Try a smaller file.");
    const coverBase64 = cover ? await readAsBase64(cover) : null;
    await apiPost("/ivy/videos", logic.buildUploadBody({
      title,
      description,
      durationSeconds: duration,
      audience,
      rightsAttested,
      fileName: file.name,
      fileBase64: base64,
      width: 0,
      height: 0,
      coverBase64,
      coverFileName: cover?.name || null,
    }));
    note.className = "form-note ok";
    note.textContent = "Video uploaded to Ivy.";
    ivyState.feedLoaded = false;
    titleEl.value = "";
    descEl.value = "";
    durationEl.value = "";
    fileEl.value = "";
    ivyState.uploading = false;
    await refreshAll();
  } catch (err) {
    ivyState.uploading = false;
    note.className = "form-note err";
    note.textContent = err.message || String(err);
  }
}

async function ivyDeleteVideo() {
  if (!ivyState.videoId) return;
  if (!confirm("Delete this video? This cannot be undone.")) return;
  try {
    const invoke = window.__TAURI_INTERNALS__?.invoke;
    if (invoke) {
      await invoke("core_request", { method: "DELETE", path: `/api/v1/ivy/videos/${encodeURIComponent(ivyState.videoId)}`, body: null });
    } else {
      await fetch(`${API}/ivy/videos/${encodeURIComponent(ivyState.videoId)}`, { method: "DELETE" });
    }
    toast("Ivy", "Video deleted.", "ok");
    ivyClosePlayer();
    await refreshAll();
  } catch (err) {
    toast("Ivy", `Delete failed: ${err.message || err}`, "bad");
  }
}

function renderIvy() {
  const [, , subtitle, sigil] = WARDS.find(([c]) => c === "ivy");
  const [label, tone] = wardState("ivy");
  const head = `<header class="module-head"><div><span class="eyebrow">MACKSIE / IVY</span><h1 class="page-title ward-title">Ivy</h1><p class="page-sub">${escapeHtml(subtitle)}</p></div><span class="badge ${tone}">${label}</span></header>${renderCoreBanner()}`;

  if (state.errors.health) {
    return `${head}<div class="banner bad"><strong>Ivy is unreachable.</strong> The Keep is not answering on 127.0.0.1:7331.</div>`;
  }
  if (ivyState.error) {
    return `${head}${roomErrorHtml(ivyState.error)}<button class="btn" id="ivy-retry">Retry</button>`;
  }

  const styleBlock = `<style>
    .ivy-filter-bar { display: flex; gap: 6px; margin: 16px 0; flex-wrap: wrap; }
    .ivy-filter-tab { padding: 6px 14px; border: 1px solid var(--gold-dim); border-radius: 4px; background: transparent; color: var(--dim); cursor: pointer; font-family: var(--sans); font-size: 0.85rem; transition: all 0.15s; }
    .ivy-filter-tab:hover { color: var(--gold); border-color: var(--gold); }
    .ivy-filter-tab.active { background: var(--gold); color: var(--bg); border-color: var(--gold); font-weight: 600; }
    .ivy-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 16px; margin-top: 16px; }
    .ivy-card { background: var(--surface-2); border: 1px solid var(--gold-dim); border-radius: 6px; padding: 14px; cursor: pointer; transition: border-color 0.15s, transform 0.1s; text-align: left; width: 100%; color: inherit; font-family: inherit; }
    .ivy-card:hover { border-color: var(--gold); transform: translateY(-1px); }
    .ivy-card-head { display: flex; align-items: center; gap: 8px; margin-bottom: 6px; }
    .ivy-card-title { font-weight: 600; color: var(--text); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
    .ivy-card-meta { font-size: 0.8rem; color: var(--dim); margin-top: 4px; }
    .ivy-card-desc { font-size: 0.85rem; color: var(--dim); margin-top: 6px; overflow: hidden; text-overflow: ellipsis; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; }
    .ivy-card-duration { font-variant-numeric: tabular-nums; }
    .ivy-player-wrap { max-width: 800px; margin: 0 auto; }
    .ivy-player-bar { display: flex; align-items: center; gap: 12px; margin-bottom: 16px; }
    .ivy-player-video { width: 100%; border-radius: 6px; background: #000; max-height: 60vh; }
    .ivy-player-info { margin-top: 16px; }
    .ivy-player-info h2 { margin: 0 0 6px; }
    .ivy-upload-form { max-width: 520px; }
    .ivy-feed-switch { display: flex; gap: 6px; margin: 16px 0 8px; flex-wrap: wrap; align-items: center; }
    .ivy-feed { height: 72vh; overflow-y: auto; scroll-snap-type: y mandatory; border: 1px solid var(--gold-dim); border-radius: 8px; background: #14101C; }
    .ivy-slide { position: relative; height: 72vh; scroll-snap-align: start; scroll-snap-stop: always; }
    .ivy-slide-video { width: 100%; height: 100%; object-fit: contain; background: #14101C; display: block; }
    .ivy-slide-overlay { position: absolute; left: 0; right: 0; bottom: 0; box-sizing: border-box; padding: 56px 96px 16px 16px; color: #fff; text-shadow: 0 1px 3px rgba(20,16,28,0.9); background: linear-gradient(to top, rgba(20,16,28,0.92) 0%, rgba(20,16,28,0.7) 55%, rgba(20,16,28,0) 100%); pointer-events: none; }
    .ivy-slide-overlay button { pointer-events: auto; }
    .ivy-slide-creator { background: none; border: none; color: #E6D9F5; font-weight: 700; font-size: 1rem; cursor: pointer; padding: 0; text-shadow: 0 1px 4px rgba(0,0,0,0.8); }
    .ivy-slide-hands { position: absolute; right: 12px; bottom: 16px; display: flex; flex-direction: column; gap: 10px; }
    .ivy-slide-hands .btn { display: inline-flex; align-items: center; justify-content: center; gap: 6px; }
    .ivy-feed-switch .btn.small { padding: 6px 14px; font-size: 0.85rem; border-radius: 4px; line-height: normal; }
    .ivy-comments-panel { margin-top: 12px; border: 1px solid var(--gold-dim); border-radius: 8px; padding: 14px; background: var(--surface-2); }
    .ivy-comment { padding: 6px 0; border-bottom: 1px solid var(--gold-dim); }
    .ivy-comment-who { color: var(--gold); font-size: 0.8rem; font-weight: 600; }
  </style>`;

  // Creator view: their name, their follower count, the follow
  // hand, and their clips, newest first.
  if (ivyState.view === "creator") {
    const page = ivyState.creatorPage;
    const logic = ivyLogic();
    const following = page && logic ? logic.isFollowing(ivyState.follows, page.creator) : false;
    const clips = page
      ? page.items.map((clip) => `
          <button class="ivy-card" data-ivy-creator-clip="${escapeHtml(clip.videoId)}">
            <div class="ivy-card-head">${formatBadge(clip.format)}
              <span class="ivy-card-duration">${formatDuration(clip.durationSeconds)}</span></div>
            <div class="ivy-card-title">${escapeHtml(clip.title)}</div>
            <div class="ivy-card-meta">${clip.rise} rise · ${clip.commentCount} ${clip.commentCount === 1 ? "comment" : "comments"}</div>
          </button>`).join("")
      : "";
    return `${head}${styleBlock}
      <div class="ivy-player-bar">
        <button class="btn" data-ivy-back-feed>&larr; Back to the feed</button>
      </div>
      ${ivyState.creatorError
        ? `<div class="banner bad">${escapeHtml(ivyState.creatorError)}</div>`
        : page
          ? `<h2 style="margin:0 0 4px">${escapeHtml(page.creator)}</h2>
             <div class="ivy-card-meta">${page.followerCount} following · ${page.items.length} clips in hand</div>
             <div style="margin:12px 0">
               <button class="btn ${following ? "" : "primary"}" id="ivy-follow-toggle">${following ? "Unfollow" : "Follow"}</button>
             </div>
             <p class="ivy-card-meta">Their clips, newest first. A clip opens in the player.</p>
             <div class="ivy-grid">${clips || `${emptyStateHtml("No public clips stand here yet.", "", "compact")}`}</div>`
          : `<div class="loader">On the road…</div>`}`;
  }

  // Feed view: the vertical river, Following | Latest.
  if (ivyState.view === "feed") {
    const logic = ivyLogic();
    const switcher = logic
      ? logic.FEEDS.map((feed) => `
          <button class="ivy-filter-tab${ivyState.feedKind === feed.key ? " active" : ""}" data-ivy-feed-kind="${escapeHtml(feed.key)}">${escapeHtml(feed.label)}</button>`).join("")
      : "";
    let river;
    if (ivyState.feedError) {
      river = `<div class="banner bad">${escapeHtml(ivyState.feedError)}</div><button class="btn" id="ivy-retry">Retry</button>`;
    } else if (!ivyState.feedLoaded) {
      river = `<div class="loader">On the road…</div>`;
    } else if (ivyState.feedItems.length === 0) {
      river = emptyHintHtml(ivyState.feedKind === "following"
        ? "Nothing here yet. Follow a creator, and their new clips will stand here, newest first."
        : "Nothing climbs the Ivy yet. Add the first clip below.");
    } else {
      river = `<div class="ivy-feed" id="ivy-feed">` + ivyState.feedItems.map((clip, index) => `
        <section class="ivy-slide" data-ivy-slide="${index}">
          <video class="ivy-slide-video" data-ivy-video="${escapeHtml(clip.videoId)}"
            src="${API}${logic.publicStreamPath(clip.videoId)}"
            ${clip.hasCover ? `poster="${API}${logic.coverPath(clip.videoId)}"` : ""}
            loop playsinline preload="${index <= ivyState.feedIndex + 1 ? "auto" : "metadata"}"></video>
          <div class="ivy-slide-overlay">
            <button class="ivy-slide-creator" data-ivy-creator="${escapeHtml(clip.creator)}">${escapeHtml(clip.creator)}</button>
            <div>${escapeHtml(clip.caption)}</div>
            <div class="ivy-card-meta" style="color:#E6D9F5">${formatDuration(clip.durationSeconds)} · ${escapeHtml(clip.format)}</div>
          </div>
          <div class="ivy-slide-hands">
            <button class="btn small" data-ivy-rise="${escapeHtml(clip.videoId)}"><svg class="ivy-hand-icon" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M8 13V3M3.5 7.5L8 3l4.5 4.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>${ivyState.risen.has(clip.videoId) ? "Risen" : "Rise"} · ${clip.rise}</button>
            <button class="btn small" data-ivy-comments="${escapeHtml(clip.videoId)}"><svg class="ivy-hand-icon" viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M2.5 3h11v7.5H7L4 13v-2.5H2.5z" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>${clip.commentCount}</button>
          </div>
        </section>`).join("") + `</div>`;
    }
    let commentsPanel = "";
    if (ivyState.commentsFor) {
      const clip = ivyState.feedItems.find((item) => item.videoId === ivyState.commentsFor);
      const list = ivyState.commentError
        ? `<div class="banner bad">${escapeHtml(ivyState.commentError)}</div>`
        : ivyState.comments === null
          ? `<div class="loader">On the road…</div>`
          : ivyState.comments.length === 0
            ? `<p class="ivy-card-meta">No words yet. Speak the first one.</p>`
            : ivyState.comments.map((comment) => `
                <div class="ivy-comment">
                  <div class="ivy-comment-who">${escapeHtml(comment.creator)}</div>
                  <div>${escapeHtml(comment.held ? `${comment.body} (held for the Table)` : comment.body)}</div>
                </div>`).join("");
      commentsPanel = `
        <section class="ivy-comments-panel">
          <div class="ivy-player-bar">
            <h3 style="margin:0">Comments${clip ? `: ${escapeHtml(clip.title)}` : ""}</h3>
            <button class="btn small" data-ivy-close-comments>Close</button>
          </div>
          ${list}
          <div class="form-row" style="margin-top:10px">
            <label for="ivy-comment-draft">Add a comment</label>
            <textarea id="ivy-comment-draft" rows="2" placeholder="Your words on this clip"></textarea>
          </div>
          <button class="btn primary" id="ivy-comment-post">Post comment</button>
          <div class="form-note" id="ivy-comment-note"></div>
        </section>`;
    }
    return `${head}${styleBlock}
      <nav class="ivy-feed-switch">
        ${switcher}
        <span class="ivy-card-meta">Newest first. No ranking, no recommendations.</span>
        <button class="btn small" data-ivy-show-list style="margin-left:auto">All clips &amp; upload</button>
      </nav>
      ${river}
      ${commentsPanel}
    `;
  }

  // Player view
  if (ivyState.view === "player") {
    const videos = state.ivy || [];
    const rawVideo = videos.find((v) => v.video_id === ivyState.videoId);
    const feedClip = rawVideo ? null
      : ivyState.feedItems.find((clip) => clip.videoId === ivyState.videoId)
        || ivyState.creatorPage?.items.find((clip) => clip.videoId === ivyState.videoId);
    const video = rawVideo || (feedClip ? {
      video_id: feedClip.videoId, title: feedClip.title, description: feedClip.description,
      format: feedClip.format, duration_seconds: feedClip.durationSeconds,
      author_identity: feedClip.creator, created_at_unix: feedClip.createdAtUnix,
      file_size_bytes: 0, file_name: "",
    } : null);
    const playerHtml = ivyState.videoUrl
      ? `<video class="ivy-player-video" controls autoplay src="${escapeHtml(ivyState.videoUrl)}"></video>`
      : `<div class="loader">Loading video…</div>`;
    return `${head}${styleBlock}
      <div class="ivy-player-wrap">
        <div class="ivy-player-bar">
          <button class="btn" id="ivy-player-back">&larr; Back to videos</button>
          ${video ? formatBadge(video.format) : ""}
          ${video ? `<button class="btn small danger" id="ivy-player-delete">Delete</button>` : ""}
        </div>
        ${playerHtml}
        ${video ? `<div class="ivy-player-info">
          <h2>${escapeHtml(video.title)}</h2>
          <div class="ivy-card-meta">
            ${formatDuration(video.duration_seconds)} · ${escapeHtml((video.author_identity || "").split(".")[0])} · ${toLocal(video.created_at_unix)}
          </div>
          ${video.description ? `<p style="margin-top:8px">${escapeHtml(video.description)}</p>` : ""}
          <div class="ivy-card-meta" style="margin-top:6px">
            ${formatBytes(video.file_size_bytes)} · ${escapeHtml(video.file_name || "")}
          </div>
          <div class="ivy-card-meta" style="margin-top:4px">
            signed by ${escapeHtml(short(video.author_identity || "", 20))}
          </div>
        </div>` : ""}
      </div>`;
  }

  // List view
  const videos = state.ivy || [];
  const filter = ivyState.filter;
  const filtered = filter === "all" ? videos : videos.filter((v) => v.format === filter);

  const tabs = [
    ["all", `All (${videos.length})`],
    ["short", `Short ≤30s (${videos.filter((v) => v.format === "short").length})`],
    ["medium", `Medium ≤5m (${videos.filter((v) => v.format === "medium").length})`],
    ["long", `Long ≤30m (${videos.filter((v) => v.format === "long").length})`],
  ];

  const tabHtml = tabs.map(([key, lbl]) =>
    `<button class="ivy-filter-tab${filter === key ? " active" : ""}" data-ivy-filter="${escapeHtml(key)}">${escapeHtml(lbl)}</button>`
  ).join("");

  const gridHtml = state.ivy == null
    ? `<div class="loader">Loading videos…</div>`
    : filtered.length === 0
      ? emptyHintHtml(`No videos${filter !== "all" ? ` in the ${escapeHtml(filter)} format` : ""} yet. Upload one below.`)
      : `<div class="ivy-grid">` + filtered.map((v) => `
          <button class="ivy-card" data-ivy-play="${escapeHtml(v.video_id)}">
            <div class="ivy-card-head">
              ${formatBadge(v.format)}
              <span class="ivy-card-duration">${formatDuration(v.duration_seconds)}</span>
            </div>
            <div class="ivy-card-title">${escapeHtml(v.title)}</div>
            ${v.description ? `<div class="ivy-card-desc">${escapeHtml(v.description)}</div>` : ""}
            <div class="ivy-card-meta">${escapeHtml((v.author_identity || "").split(".")[0])} · ${toDate(v.created_at_unix)}</div>
          </button>`).join("") + `</div>`;

  const uploadForm = `
    <section style="margin-top:24px">
      <h2 class="section-title">Upload a video</h2>
      <div class="card ivy-upload-form">
        <div class="form-row">
          <label for="ivy-upload-title">Title</label>
          <input id="ivy-upload-title" type="text" placeholder="My video" />
        </div>
        <div class="form-row">
          <label for="ivy-upload-desc">Description (optional)</label>
          <textarea id="ivy-upload-desc" rows="2" placeholder="What is this video about?"></textarea>
        </div>
        <p class="form-note">The format follows the length: short up to 30 seconds, medium up to 5 minutes, long up to 4 hours (a film, up to 2 GB).</p>
        <div class="form-row">
          <label for="ivy-upload-duration">Duration (seconds)</label>
          <input id="ivy-upload-duration" type="number" min="1" placeholder="30" />
        </div>
        <div class="form-row">
          <label for="ivy-upload-file">Video file</label>
          <input id="ivy-upload-file" type="file" accept="video/*" />
        </div>
        <div class="form-row">
          <label for="ivy-upload-audience">Who may see it</label>
          <select id="ivy-upload-audience">
            <option value="private">Private, only me</option>
            <option value="public">Public: on the Ivy</option>
          </select>
        </div>
        <div class="form-row">
          <label for="ivy-upload-cover">Cover frame (optional picture)</label>
          <input id="ivy-upload-cover" type="file" accept="image/*" />
        </div>
        <div class="form-row">
          <label>
            <input id="ivy-upload-rights" type="checkbox" />
            I have the rights or permission to share this video publicly (needed for a public clip).
          </label>
        </div>
        <button class="btn primary" id="ivy-upload-submit"${ivyState.uploading ? " disabled" : ""}>${ivyState.uploading ? "Uploading…" : "Upload"}</button>
        <div class="form-note" id="ivy-upload-note"></div>
      </div>
    </section>`;

  return `${head}${styleBlock}
    <div class="ivy-player-bar"><button class="btn primary" data-ivy-show-feed>&#9654; Watch the feed</button></div>
    <nav class="ivy-filter-bar">${tabHtml}</nav>
    <h2 class="section-title">Videos <span class="count">${filtered.length}</span></h2>
    ${gridHtml}
    ${uploadForm}
  `;
}

function renderWard(slug) {
  const ward = WARDS.find(([candidate]) => candidate === slug);
  if (!ward) return `<h1 class="page-title">Unknown module</h1><p class="page-sub">No canonical Ward uses that address.</p><a class="btn" href="#/modules">Return to Modules</a>`;
  const [, name, subtitle, sigil] = ward;
  if (slug === "kingdom") return renderKingdom(slug, name, sigil);
  if (slug === "plaza") return renderPlaza();
  if (slug === "ivy") return renderIvy();
  if (DOOR_PITCHES[slug]) return renderForetoldDoor(slug, name, sigil);
  const [label, tone, evidence] = wardState(slug);
  return `<header class="module-head"><div><span class="eyebrow">MACKSIE / ${escapeHtml(slug.toUpperCase())}</span><h1 class="page-title ward-title">${escapeHtml(name)}</h1><p class="page-sub">${escapeHtml(subtitle)}</p></div><span class="badge ${tone}">${label}</span></header>
    ${renderCoreBanner()}
    <section class="ward-stage"><div class="ward-sigil" aria-hidden="true">${textGlyph(sigil)}</div><div><h2>${escapeHtml(label)}</h2><p>${escapeHtml(evidence)}</p><p class="honest-note">No concept portraits, balances, rankings, media, or activity are being presented as real. This surface will fill only from signed local state and attached modules.</p></div></section>
    <div class="grid"><article class="card"><h3>Authority boundary</h3><p>Every durable cross-module action uses a typed resource reference plus an explicit Kin grant. This Ward cannot silently read another Ward’s data.</p></article><article class="card"><h3>Local state</h3><p>${state.errors.health ? "Core is unavailable; cached presentation remains reachable." : "Core evidence was checked on this device."}</p></article><article class="card"><h3>Implementation</h3><p>${escapeHtml(evidence)}</p></article></div>
    <div class="item-actions"><a class="btn" href="#/modules">All modules</a>${slug === "beacon" ? `<a class="btn secondary" href="#/kin">Pair and trust</a>` : ""}</div>`;
}

/* ------------------------------------------------------------------ *
 *  Manor dashboard
 * ------------------------------------------------------------------ */

function renderCoreBanner() {
  if (state.errors.health) {
    return `<div class="banner bad"><strong>Macksie isn't answering yet.</strong> It is trying again on its own.</div>`;
  }
  return "";
}

function renderSyncPanel() {
  if (state.errors.delivery) {
    return `<div class="item-error">${escapeHtml(state.errors.delivery)}</div>`;
  }
  if (!state.delivery) return `<div class="loader">Loading…</div>`;
  const parts = [];
  if (state.delivery.pending === 0 && state.delivery.delivered === 0) {
    parts.push(`${emptyStateHtml("Nothing has been queued for another device yet.", "", "compact")}`);
  } else {
    if (state.delivery.delivered > 0) {
      parts.push(
        `<div class="sync-line"><span class="badge ok">SYNCED</span><span>${state.delivery.delivered} signed event${state.delivery.delivered === 1 ? "" : "s"} delivered to a peer.</span></div>`,
      );
    }
    if (state.delivery.pending > 0) {
      parts.push(
        `<div class="sync-line"><span class="badge warn">PENDING</span><span>${state.delivery.pending} event${state.delivery.pending === 1 ? "" : "s"} waiting on an offline peer.</span></div>`,
      );
      parts.push(
        `<div class="item-list" style="margin-top:8px">` +
          state.delivery.pending_entries
            .map(
              (e) => `<div class="item">
                <div class="item-title"><span>${escapeHtml(e.kind.replace(/_/g, " "))}</span><span class="badge warn">waiting</span></div>
                <div class="item-meta">for ${escapeHtml(e.audience_identity)} · ${toLocal(e.created_at_unix)} · ${e.attempts} attempt${e.attempts === 1 ? "" : "s"}</div>
                ${e.last_error ? `<div class="item-error">last error: ${escapeHtml(e.last_error)}</div>` : ""}
              </div>`,
            )
            .join("") +
          `</div>`,
      );
    }
  }
  return parts.join("");
}

function renderPersonCards() {
  if (state.errors.relationships) {
    return `<div class="item-error">${escapeHtml(state.errors.relationships)}</div>`;
  }
  if (!state.relationships) return `<div class="loader">Loading…</div>`;
  if (state.relationships.length === 0) {
    return `<div class="empty">No people yet. Add someone under <a href="#/kin">Kin</a>.</div>`;
  }
  const me = state.identity?.identity || "";
  return state.relationships
    .map((rel) => {
      const other = otherParty(rel, me);
      const st = relationshipStateLabel(rel.state);
      const grants = (state.grants || []).filter(
        (g) =>
          g.audience_identity === other.identity || g.issuer_identity === other.identity,
      );
      const activeGrants = grants.filter((g) => {
        const r = grantRevokedState(g);
        return !r.revoked && !(g.expires_at_unix && g.expires_at_unix < Date.now() / 1000);
      });
      const caps = [...new Set(activeGrants.map((g) => g.capability))];
      const sync = personSync(other.identity);
      const awaitingMe = rel.state === "proposed" && rel.party_b_identity === me;
      return `<article class="person-card">
        <h3>
          <span>${escapeHtml(other.label)}</span>
          <span class="badge ${st.tone}">${st.text}</span>
        </h3>
        <div class="person-id">${escapeHtml(other.identity)}</div>
        <div class="person-caps">
          ${caps.length === 0 ? `<span class="cap-chip">no live grants</span>` : caps.map((c) => `<span class="cap-chip live">${escapeHtml(capLabel(c))}</span>`).join("")}
        </div>
        ${
          awaitingMe
            ? `<div class="sync-line"><span class="badge warn">REQUEST</span><span>awaiting your decision: <a href="#/kin">review</a></span></div>`
            : ""
        }
        ${
          sync
            ? `<div class="sync-line"><span class="badge ${sync.tone}">${sync.text}</span></div>`
            : ""
        }
        <div class="item-actions">
          <a class="btn small" href="#/kin">Review access</a>
        </div>
      </article>`;
    })
    .join("");
}

function renderWards() {
  const caps = state.announce?.payload?.capabilities;
  if (state.errors.announce) {
    return `<div class="item-error">${escapeHtml(state.errors.announce)}</div>`;
  }
  if (!caps) return `<div class="loader">Loading…</div>`;
  if (caps.length === 0) return `${emptyStateHtml("No Wards advertised by this Core.", "", "compact")}`;
  const order = { live: 0, progress: 1, foretold: 2 };
  const label = { live: "LIVE", progress: "IN DEV", foretold: "COMING" };
  return [...caps]
    .sort((a, b) => (order[a.status] || 9) - (order[b.status] || 9))
    .map(
      (w) => `<div class="ward-card">
        <span class="dot ${w.status}"></span>
        <span class="ward-name">${escapeHtml(w.ward.charAt(0).toUpperCase() + w.ward.slice(1))}</span>
        <span class="ward-status" style="color:${w.status === "live" ? "var(--gold)" : w.status === "progress" ? "var(--amber)" : "var(--text-faint)"}">${label[w.status]}</span>
      </div>`,
    )
    .join("");
}

function titleWord(word) {
  const w = String(word || "");
  return w ? w.charAt(0).toUpperCase() + w.slice(1) : w;
}

/* The language switch (i18n.js): chrome words follow the chosen language;
 * space names are names and stay as they are. */
function tr(words) {
  return window.MacksieI18n ? window.MacksieI18n.t(words) : words;
}
if (typeof window !== "undefined") window.addEventListener("macksie-lang", () => { renderWardRail._last = null; render(); });

function homeGreeting() {
  const h = new Date().getHours();
  const part = h < 5 ? "Good night" : h < 12 ? "Good morning" : h < 18 ? "Good afternoon" : "Good evening";
  const member = typeof dp0 !== "undefined" && dp0.session && typeof dp0.session.member === "function" ? dp0.session.member() : null;
  const who = titleWord((member && !member.troll && (member.displayName || member.accountName)) || (state.identity && state.identity.display_name) || "");
  return who ? `${tr(part)}, ${who}` : tr(part);
}

function renderManor() {
  return `<div class="home">
    <header class="home-head">
      <h1 class="page-title home-greet">${escapeHtml(homeGreeting())}</h1>
      <p class="page-sub">${escapeHtml(tr("Pick a space to open it."))}</p>
    </header>
    ${state.errors.health ? renderCoreBanner() : ""}
    ${pickerInviteHtml()}
    ${renderButterflyHome()}
    ${renderHomeDoors()}
  </div>`;
}

/* "This computer" — who this node is, its people, its sync and the
 * member's phone. It stood under the butterfly and pushed the home
 * past one screen; it is one labelled click away instead. */
function renderHouse() {
  const id = state.identity;
  const pendingRequests = (state.relationships || []).filter(
    (r) => r.state === "proposed" && r.party_b_identity === id?.identity,
  ).length;
  const unread = (state.notifications || []).filter((n) => !n.read).length;
  return `
    <header class="module-head"><div><h1 class="page-title">This computer</h1><p class="page-sub">Who this computer is, the people it knows, what is still syncing, and your phone number.</p></div></header>
    ${renderCoreBanner()}
    <h2 class="section-title">This node, in plain state</h2>
    <p class="page-sub">${escapeHtml(id?.display_name || "This node")} · ${escapeHtml(id?.identity || "…")} · device ${escapeHtml(state.device?.device_name || "…")}</p>
    <div class="grid">
      <div class="card">
        <h3>Identity</h3>
        ${state.errors.identity ? `<div class="item-error">${escapeHtml(state.errors.identity)}</div>` : !id ? `<div class="loader">Loading…</div>` : `<dl class="kv">
          <dt>Name</dt><dd>${escapeHtml(id.display_name)}</dd>
          <dt>Identity</dt><dd class="mono">${escapeHtml(id.identity)}</dd>
          <dt>Node</dt><dd>${escapeHtml(id.node_name)}</dd>
        </dl>`}
      </div>
      <div class="card">
        <h3>Device</h3>
        ${state.errors.device ? `<div class="item-error">${escapeHtml(state.errors.device)}</div>` : !state.device ? `<div class="loader">Loading…</div>` : `<dl class="kv">
          <dt>Name</dt><dd>${escapeHtml(state.device.device_name)}</dd>
          <dt>Type</dt><dd>${escapeHtml(state.device.device_type)}</dd>
          <dt>ID</dt><dd class="mono">${short(state.device.device_id)}</dd>
        </dl>`}
      </div>
      <div class="card">
        <h3>Health</h3>
        ${state.errors.health ? `<div class="item-error">${escapeHtml(state.errors.health)}</div>` : !state.health ? `<div class="loader">Loading…</div>` : `<dl class="kv">
          <dt>Status</dt><dd>${escapeHtml(state.health.status)}</dd>
          <dt>Service</dt><dd>${escapeHtml(state.health.service)}</dd>
          <dt>Version</dt><dd>${escapeHtml(state.health.version)}</dd>
        </dl>`}
      </div>
      <div class="card">
        <h3>Network</h3>
        ${state.errors.network ? `<div class="item-error">${escapeHtml(state.errors.network)}</div>` : !state.network ? `<div class="loader">Loading…</div>` : `<dl class="kv">
          <dt>Local</dt><dd class="mono">${escapeHtml(state.network.local_url)}</dd>
          <dt>LAN</dt><dd>${state.network.lan_enabled ? escapeHtml(state.network.lan_url || "Enabled") : "Disabled"}</dd>
          <dt>Port</dt><dd>${escapeHtml(String(state.network.lan_port ?? "—"))}</dd>
        </dl>`}
      </div>
    </div>

    <h2 class="section-title">People <span class="count">${state.relationships?.length ?? "…"}</span>
      ${pendingRequests > 0 ? `<span class="badge warn">${pendingRequests} request${pendingRequests === 1 ? "" : "s"} need${pendingRequests === 1 ? "s" : ""} your decision</span>` : ""}
      ${unread > 0 ? `<span class="badge info">${unread} unread alert${unread === 1 ? "" : "s"}</span>` : ""}
    </h2>
    <div class="grid">${renderPersonCards()}</div>

    <h2 class="section-title">Sync state <span class="count">${state.delivery ? `${state.delivery.pending} pending` : "…"}</span></h2>
    ${renderSyncPanel()}

    <h2 class="section-title">${escapeHtml(FacesLib.PHONE_HEADING)}</h2>
    ${renderPhoneSection()}
  `;
}

/* ------------------------------------------------------------------ *
 *  The Phone section (run 14 lane D) — the member's own phone
 *  number, on the home face where the member's own state stands.
 *  State display, add/change box, code-confirm box, remove button;
 *  every label in plain words. When Core's phone road refuses
 *  because no messaging provider is configured, the section shows
 *  the honest not-switched-on state and the boxes stay shut.
 * ------------------------------------------------------------------ */

function renderPhoneSection() {
  const view = phoneState.view;
  if (!view) {
    return `<div class="card"><p class="hint">${phoneState.loading ? "Loading…" : "Your phone number state has not loaded yet."}</p></div>`;
  }
  const off = view.state === "off";
  let body = `<p>${escapeHtml(view.words)}</p>`;
  if (view.state === "none" || view.state === "verified") {
    body += `
      <div class="form-row">
        <label for="phone-number">Phone number</label>
        <input id="phone-number" type="tel" autocomplete="tel" placeholder="For example 555 010 0142" />
        <p class="hint">Macksie texts a code to this number. The code proves the number is yours; nothing is saved as proved until the code comes back.</p>
      </div>
      <button class="btn primary" id="phone-add" type="button">${view.state === "verified" ? "Change my number" : "Add my number"}</button>`;
  }
  if (view.state === "pending") {
    body += `
      <div class="form-row">
        <label for="phone-code">Code from the text</label>
        <input id="phone-code" type="text" inputmode="numeric" autocomplete="one-time-code" placeholder="The code in the text message" />
        <p class="hint">Type the code exactly as it arrived. Codes go stale, if it does not work, add the number again to get a fresh one.</p>
      </div>
      <button class="btn primary" id="phone-verify" type="button">Prove this number is mine</button>`;
  }
  if (view.state === "verified" || view.state === "pending") {
    body += `<div style="margin-top:10px"><button class="btn" id="phone-remove" type="button">Remove my number</button></div>`;
  }
  if (off) {
    body += `<p class="hint">The boxes stay shut until phone numbers are switched on: there is nowhere for a code to come from yet.</p>`;
  }
  return `<div class="card" id="phone-section">${body}${phoneState.note ? `<div class="form-note">${escapeHtml(phoneState.note)}</div>` : ""}</div>`;
}

async function loadPhoneSection() {
  if (phoneState.loading) return;
  phoneState.loading = true;
  try {
    phoneState.view = await dp0Faces().phone();
  } catch (error) {
    phoneState.view = FacesLib.phoneView(null, error);
  }
  phoneState.loading = false;
  if (currentPage() === "home") {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderManor(); bindPage("manor"); dp0AfterRender("home"); }
  }
}

function bindPhoneSection() {
  if (phoneState.view === null && !phoneState.loading) loadPhoneSection();
  const rerender = () => {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderManor(); bindPage("manor"); dp0AfterRender("home"); }
  };
  document.getElementById("phone-add")?.addEventListener("click", async () => {
    const number = document.getElementById("phone-number")?.value || "";
    if (!number.trim()) { phoneState.note = "Type your phone number first."; rerender(); return; }
    phoneState.note = null;
    phoneState.view = await dp0Faces().phoneAdd(number);
    rerender();
  });
  document.getElementById("phone-verify")?.addEventListener("click", async () => {
    const code = document.getElementById("phone-code")?.value || "";
    if (!code.trim()) { phoneState.note = "Type the code from the text first."; rerender(); return; }
    phoneState.note = null;
    phoneState.view = await dp0Faces().phoneVerify(code);
    rerender();
  });
  document.getElementById("phone-remove")?.addEventListener("click", async () => {
    phoneState.note = null;
    phoneState.view = await dp0Faces().phoneRemove();
    rerender();
  });
}

/* ------------------------------------------------------------------ *
 *  Kin management
 * ------------------------------------------------------------------ */

/* The Kin picker (founder fix 2026-12-01): "Propose a relationship"
 * offers the people this node actually knows — from the Core's
 * /kin/people road: the accounts on this Core, the invite tree, and
 * the Kin world already standing — as tappable cards, in plain
 * name order. Tap a person, give them a label, send. The propose
 * call is the unchanged road; only its input stopped being typed.
 * A manual identity survives only as the small "Someone not listed"
 * option under the picker. */
const kinPickerState = { selectedIdentity: "", manualOpen: false };

function renderKinPicker() {
  if (state.errors.kinPeople) {
    return `<div class="item-error">${escapeHtml(state.errors.kinPeople)}</div>`;
  }
  if (!state.kinPeople) return `<div class="loader">Loading…</div>`;
  const view = FacesLib.kinPeopleView(state.kinPeople);
  const selected =
    view.people.find((person) => person.identity === kinPickerState.selectedIdentity) || null;
  const cards = view.people
    .map((person) => {
      const standing =
        person.relationshipState === "active" || person.relationshipState === "proposed";
      const st = person.relationshipState
        ? relationshipStateLabel(person.relationshipState)
        : null;
      const where = person.onThisNode
        ? person.accountState === "pending"
          ? "invited, not joined yet"
          : "on this node"
        : "already in your Kin world";
      const invited = person.invitedBy ? ` · invited by ${escapeHtml(person.invitedBy)}` : "";
      const inner = `
          <h3><span>${escapeHtml(person.displayName)}</span>${st ? `<span class="badge ${st.tone}">${st.text}</span>` : ""}</h3>
          <div class="person-id">${escapeHtml(person.identity)} · ${where}${invited}</div>`;
      if (standing) {
        return `<article class="person-card kin-person">${inner}<div class="hint">You already have a ${escapeHtml(person.relationshipState)} relationship with ${escapeHtml(person.displayName)}.</div></article>`;
      }
      const chosen = selected && selected.identity === person.identity;
      return `<button type="button" class="person-card kin-person kin-pick${chosen ? " selected" : ""}" data-kin-pick="${escapeHtml(person.identity)}">${inner}<div class="hint">${chosen ? "Chosen: give them a label below and send the proposal." : "Tap to propose a relationship with this person."}</div></button>`;
    })
    .join("");
  return `
    <p class="page-sub">Choose a person you know, give them a label, and send the proposal. This list is only people on this node and people already in your Kin world: there is no discovery and there are no strangers here.</p>
    ${view.count === 0 ? `${emptyStateHtml("No one else is on this node yet.", "", "compact")}` : `<div class="grid">${cards}</div>`}
    <div class="card" style="margin-top:12px">
      <form id="propose-form" data-nosubmit>
        ${selected ? `<p class="hint">Proposing to <strong>${escapeHtml(selected.displayName)}</strong> (${escapeHtml(selected.identity)}).</p>` : `<p class="hint">Choose a person above first, then send the proposal.</p>`}
        <div class="form-row">
          <label for="propose-label">Your private label for this person (visible only to you and them)</label>
          <input id="propose-label" type="text" placeholder="child, parent, friend…" autocomplete="off" />
        </div>
        <button class="btn primary" id="propose-submit">Send proposal</button>
        <div class="form-note" id="propose-note"></div>
      </form>
      <div class="kin-manual">
        ${kinPickerState.manualOpen ? `<div class="form-row"><label for="propose-identity">Identity of someone not listed</label><input id="propose-identity" type="text" placeholder="scarlett.macksie.com" autocomplete="off" /></div>` : `<button type="button" class="btn small" id="propose-manual-toggle">Someone not listed</button>`}
      </div>
    </div>`;
}

function renderKin() {
  const me = state.identity?.identity || "";
  const relationships = state.relationships || [];
  const grants = state.grants || [];
  const pendingForMe = relationships.filter(
    (r) => r.state === "proposed" && r.party_b_identity === me,
  );
  const mineActive = grants.filter((g) => g.issuer_identity === me);

  return `
    <header class="module-head"><div><h1 class="page-title">Kin</h1>
    <p class="page-sub">Your people, and exactly what each of them can see.</p></div><div class="head-actions"><a class="btn secondary" href="#/contacts">Address book</a></div></header>

    <h2 class="section-title">Requests awaiting your decision <span class="count">${pendingForMe.length}</span></h2>
    ${
      pendingForMe.length === 0
        ? `${emptyStateHtml("No pending requests. New relationship proposals will appear here.", "", "compact")}`
        : `<div class="item-list">` +
          pendingForMe
            .map(
              (r) => `<div class="item">
            <div class="item-title"><span>${escapeHtml(r.party_a_label || r.party_a_identity.split(".")[0])}</span><span class="badge warn">PROPOSED</span></div>
            <div class="item-meta">${escapeHtml(r.party_a_identity)} · proposed ${toLocal(r.created_at_unix)}</div>
            <div class="item-actions">
              <button class="btn primary" data-action="respond" data-id="${escapeHtml(r.relationship_id)}" data-accept="1">Accept</button>
              <button class="btn" data-action="respond" data-id="${escapeHtml(r.relationship_id)}" data-accept="0">Decline</button>
            </div>
          </div>`,
            )
            .join("") +
          `</div>`
    }

    <h2 class="section-title">Propose a relationship</h2>
    ${renderKinPicker()}

    <h2 class="section-title">Relationships <span class="count">${relationships.length}</span></h2>
    ${
      state.errors.relationships
        ? `<div class="item-error">${escapeHtml(state.errors.relationships)}</div>`
        : relationships.length === 0
          ? `${emptyStateHtml("No relationships yet.", "", "compact")}`
          : `<div class="item-list">` +
            relationships
              .map((r) => {
                const other = otherParty(r, me);
                const st = relationshipStateLabel(r.state);
                const relGrants = grants.filter(
                  (g) =>
                    g.audience_identity === other.identity ||
                    g.issuer_identity === other.identity,
                );
                return `<div class="item">
              <div class="item-title">
                <span>${escapeHtml(other.label)} <span class="card-title-sub">${escapeHtml(other.identity)}</span></span>
                <span class="badge ${st.tone}">${st.text}</span>
              </div>
              <div class="item-meta">relationship ${short(r.relationship_id, 10)} · since ${toDate(r.created_at_unix)} · ${relGrants.length} grant${relGrants.length === 1 ? "" : "s"} referenced</div>
              <div class="item-actions">
                <a class="btn small" href="#/photos">Review access</a>
                ${r.state === "active" ? `<button class="btn small danger" data-action="end" data-id="${escapeHtml(r.relationship_id)}">End relationship</button>` : ""}
              </div>
            </div>`;
              })
              .join("") +
            `</div>`
    }

    <h2 class="section-title">Grants you issued <span class="count">${mineActive.length}</span></h2>
    ${
      state.errors.grants
        ? `<div class="item-error">${escapeHtml(state.errors.grants)}</div>`
        : mineActive.length === 0
          ? `<div class="empty">No grants issued yet. Grant album access on the <a href="#/photos">Photos</a> page.</div>`
          : `<div class="item-list">` +
            mineActive
              .map((g) => {
                const rv = grantRevokedState(g);
                return `<div class="item">
              <div class="item-title">
                <span>${escapeHtml(capLabel(g.capability))} → ${escapeHtml(g.audience_identity.split(".")[0])}</span>
                <span class="badge ${rv.revoked ? rv.state.tone : "neutral"}">${rv.revoked ? rv.state.text : "ACTIVE"}</span>
              </div>
              <div class="permission-sentence">${escapeHtml(capabilitySentence(g.capability, g))}</div>
              <div class="item-meta">grant ${short(g.grant_id, 10)} · resource ${escapeHtml(g.resource_id)}${g.audience_device_id ? ` · device ${short(g.audience_device_id, 10)}` : ""}</div>
              ${
                rv.revoked
                  ? `<div class="hint" style="margin-top:6px">This device has stopped authorizing this grant. Previously downloaded copies on the recipient's devices cannot be erased remotely.</div>`
                  : `<div class="item-actions"><button class="btn small danger" data-action="revoke" data-id="${escapeHtml(g.grant_id)}">Revoke access</button></div>`
              }
            </div>`;
              })
              .join("") +
            `</div>`
    }

    <h2 class="section-title">Grants others issued to you <span class="count">${grants.length - mineActive.length}</span></h2>
    ${
      grants.filter((g) => g.issuer_identity !== me).length === 0
        ? `${emptyStateHtml("Nothing yet.", "", "compact")}`
        : `<div class="item-list">` +
          grants
            .filter((g) => g.issuer_identity !== me)
            .map((g) => {
              const rv = grantRevokedState(g);
              return `<div class="item">
            <div class="item-title">
              <span>${escapeHtml(capLabel(g.capability))} from ${escapeHtml(g.issuer_identity.split(".")[0])}</span>
              <span class="badge ${rv.revoked ? rv.state.tone : "ok"}">${rv.revoked ? rv.state.text : "ACTIVE"}</span>
            </div>
            <div class="permission-sentence">${escapeHtml(capabilitySentence(g.capability, g))}</div>
            <div class="item-meta">grant ${short(g.grant_id, 10)} · resource ${escapeHtml(g.resource_id)}</div>
            ${rv.revoked ? `<div class="hint" style="margin-top:6px">Future access is refused. Copies already downloaded while access was active cannot be erased by the issuer.</div>` : ""}
          </div>`;
            })
            .join("") +
          `</div>`
    }

    <h2 class="section-title">Device trust <span class="count">${state.trusted?.length ?? "…"}</span></h2>
    ${
      state.errors.trusted
        ? `<div class="item-error">${escapeHtml(state.errors.trusted)}</div>`
        : !state.trusted
          ? `<div class="loader">Loading…</div>`
          : state.trusted.length === 0
            ? `${emptyStateHtml("No trusted devices yet. Pair one from this Core's dashboard.", "", "compact")}`
            : `<div class="item-list">` +
              state.trusted
                .map(
                  (d) => `<div class="item">
              <div class="item-title"><span>${escapeHtml(d.device_name)}</span><span class="badge ok">TRUSTED</span></div>
              <div class="item-meta">${escapeHtml(d.device_type)} · device ${short(d.device_id, 10)} · identity ${escapeHtml(d.identity)} · paired ${toLocal(d.paired_at_unix)}</div>
            </div>`,
                )
                .join("") +
              `</div>`
    }
  `;
}

/* ------------------------------------------------------------------ *
 *  Photos (space 7)
 * ------------------------------------------------------------------ */

function renderPhotosFace() {
  // UI v2 (2026-12-18): the old test-album prototype (album id card,
  // grant forms, "test flow" buttons) is gone; Photos is your photos.
  const count = (shelf) => (libState.summary && libState.summary[shelf] ? libState.summary[shelf].count : "…");
  return `
    <section class="portrait-hero" aria-labelledby="portrait-title">
      <div class="portrait-hero-inner">
        <h1 class="page-title" id="portrait-title">Photos</h1>
        <p class="page-sub">Your photos and songs, kept on your own computer.</p>
      </div>
    </section>

    <section class="portrait-stats" aria-label="What you keep">
      <div class="portrait-stat">
        <span class="portrait-stat-number">${count("pictures")}</span>
        <span class="portrait-stat-label">Photos</span>
      </div>
      <div class="portrait-stat">
        <span class="portrait-stat-number">${count("music")}</span>
        <span class="portrait-stat-label">Songs</span>
      </div>
    </section>

    ${renderLibraryPhotosSection()}

    ${renderLibraryMusicSection()}
  `;
}

/* ------------------------------------------------------------------ *
 *  Files (space 32)
 * ------------------------------------------------------------------ */

function renderFilesFace() {
  return `
    <header class="module-head"><div><h1 class="page-title">Vault</h1><p class="page-sub">Your files and your passwords, kept at home in the Strongroom.</p></div></header>
    <div class="item-actions"><a class="btn btn-accent" href="#/ward/passwords">Passwords: sealed on your device, readable by nobody else</a><a class="btn" href="#/sync">Sync: your other machines and backups</a></div>
    ${renderLibraryFilesSection()}
  `;
}

/* ------------------------------------------------------------------ *
 *  Vault
 * ------------------------------------------------------------------ */

function renderVault() {
  const files = state.files || [];
  const delivery = state.delivery;
  return `
    <h1 class="page-title">Vault</h1>
    <p class="page-sub">Files stored on this Core, reachable from your paired devices. Uploads are stored under this device's ID.</p>

    <div class="card" style="margin-bottom:16px">
      <h3>Upload a file</h3>
      <div class="form-row">
        <label for="vault-file">Choose a file</label>
        <input id="vault-file" type="file" />
      </div>
      <div class="form-row">
        <label style="display:flex;align-items:center;gap:6px">
          <input id="vault-public" type="checkbox" /> Public (reachable by anyone who can reach this Core)
        </label>
      </div>
      <button class="btn primary" id="vault-upload">Upload</button>
      <div class="form-note" id="vault-note"></div>
    </div>

    <h2 class="section-title">Files <span class="count">${files.length}</span></h2>
    ${
      state.errors.files
        ? `<div class="item-error">${escapeHtml(state.errors.files)}</div>`
        : files.length === 0
          ? `${emptyStateHtml("No files yet.", "", "compact")}`
          : `<div class="item-list">` +
            files
              .map(
                (f) => `<div class="item">
            <div class="item-title">
              <a href="${API}/files/${encodeURIComponent(f.file_id)}/content" download>${escapeHtml(f.file_name)}</a>
              <span class="badge ${f.visibility === "public" ? "info" : "neutral"}">${escapeHtml(f.visibility)}</span>
            </div>
            <div class="item-meta">${formatBytes(f.size_bytes)} · ${escapeHtml(f.content_type)} · uploaded ${toLocal(f.uploaded_at_unix)}</div>
          </div>`,
              )
              .join("") +
            `</div>`
    }

    <h2 class="section-title">Sync / outbox</h2>
    ${renderSyncPanel()}
    <div class="hint" style="margin-top:8px">${delivery ? `${delivery.pending} event${delivery.pending === 1 ? "" : "s"} still waiting on an offline peer; ${delivery.delivered} delivered.` : ""}</div>
  `;
}

/* ------------------------------------------------------------------ *
 *  Com
 * ------------------------------------------------------------------ */

function renderCom() {
  const keys = state.comKeys || [];
  const messages = (state.messages || [])
    .filter((m) => m.content_type === "application/vnd.macksie.e2ee")
    .reverse();
  return `
    <h1 class="page-title">Com</h1>
    <p class="page-sub">End-to-end encrypted messaging. Messages are encrypted before they reach the Core, only the recipient's X25519 key can decrypt them.</p>

    <h2 class="section-title">Key exchange</h2>
    <div class="card">
      ${
        state.errors.comKeys
          ? `<div class="item-error">${escapeHtml(state.errors.comKeys)}</div>`
          : keys.length === 0
            ? `${emptyStateHtml("No exchange keys published yet.", "", "compact")}`
            : `<div class="item-list">` +
              keys
                .map(
                  (k) => `<div class="item">
              <div class="item-title"><span>${escapeHtml(k.identity)}</span><span class="badge info">KEY PUBLISHED</span></div>
              <div class="item-meta">${escapeHtml(k.device_name)} · device ${short(k.device_id, 10)}</div>
              <div class="mono" style="margin-top:4px">${escapeHtml(String(k.exchange_public_key_base64 || "").slice(0, 40))}…</div>
            </div>`,
                )
                .join("") +
              `</div>`
      }
      <p class="hint">This Core holds this device's exchange key. Asking it to publish signs that key under this node's identity: you never type a key here, and the desktop never makes one up.</p>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="com-publish">Ask this Core to publish its key</button>
      </div>
      <div class="form-note" id="com-key-note"></div>
    </div>

    <h2 class="section-title">Compose</h2>
    <div class="card">
      <div class="form-row">
        <label for="com-recipient">Recipient identity</label>
        <input id="com-recipient" type="text" placeholder="scarlett.macksie.com" autocomplete="off" />
      </div>
      <div class="form-row">
        <label for="com-text">Message</label>
        <textarea id="com-text" rows="3" placeholder="Your message…"></textarea>
      </div>
      <button class="btn primary" id="com-send">Encrypt & send</button>
      <div class="form-note" id="com-send-note"></div>
    </div>

    <h2 class="section-title">Inbox <span class="count">${messages.length}</span></h2>
    ${
      state.errors.messages
        ? `<div class="item-error">${escapeHtml(state.errors.messages)}</div>`
        : messages.length === 0
          ? `${emptyStateHtml("No encrypted messages yet.", "", "compact")}`
          : `<div class="item-list">` +
            messages
              .map(
                (m) => `<div class="item" data-msg="${escapeHtml(m.message_id)}">
            <div class="item-title"><span>${escapeHtml(m.identity)}</span><span class="item-meta">${toLocal(m.accepted_at_unix)}</span></div>
            <div class="mono" style="margin:6px 0">${escapeHtml(String(m.body).slice(0, 90))}…</div>
            <div class="item-actions">
              <button class="btn small" data-action="decrypt" data-id="${escapeHtml(m.message_id)}" data-body="${escapeHtml(m.body)}">Decrypt</button>
              <span class="hint" id="decrypted-${escapeHtml(m.message_id)}"></span>
            </div>
          </div>`,
              )
              .join("") +
            `</div>`
    }
  `;
}

/* ------------------------------------------------------------------ *
 *  actions / event binding
 * ------------------------------------------------------------------ */

async function bindPage(page) {
  if (page === "manor") { bindSpaceGrid(); bindButterflyHome(); bindPhoneSection(); }
  if (page === "modules") {
    document.getElementById("module-search")?.addEventListener("input", filterModules);
    bindSpaceGrid();
  }
  if (page === "kin") {
    document.getElementById("propose-form")?.addEventListener("submit", proposeRelationship);
    document.getElementById("propose-submit")?.addEventListener("click", proposeRelationship);
    const rerenderKin = () => {
      const el = document.getElementById("page");
      if (el) {
        el.innerHTML = renderKin();
        bindPage("kin");
        dp0AfterRender("kin");
      }
    };
    document.querySelectorAll("[data-kin-pick]").forEach((card) => {
      card.addEventListener("click", () => {
        kinPickerState.selectedIdentity = card.dataset.kinPick;
        kinPickerState.manualOpen = false;
        rerenderKin();
        document.getElementById("propose-label")?.focus();
      });
    });
    document.getElementById("propose-manual-toggle")?.addEventListener("click", () => {
      kinPickerState.manualOpen = true;
      kinPickerState.selectedIdentity = "";
      rerenderKin();
      document.getElementById("propose-identity")?.focus();
    });
  }
  if (page === "files") bindMemberShelves();
  if (page === "photos") {
    bindMemberShelves();
    document.getElementById("grant-form")?.addEventListener("submit", issueAlbumGrant);
    document.getElementById("grant-submit")?.addEventListener("click", issueAlbumGrant);
    document.getElementById("test-album-grant-local")?.addEventListener("click", testAlbumGrantLocal);
  }
  if (page === "vault") {
    document.getElementById("vault-upload")?.addEventListener("click", uploadFile);
  }
  if (page === "com") {
    document.getElementById("com-publish")?.addEventListener("click", publishComKey);
    document.getElementById("com-send")?.addEventListener("click", sendComMessage);
  }
  if (page === "plaza") {
    // Initial load: only the topic index is fetched on entry; deeper views
    // are pulled on demand by plazaGo() so navigating back is cheap.
    if (plazaState.topics === null && plazaState.view === "list") plazaGo("list");
    if (plazaState.wall === null && !plazaState.wallError && !plazaState.wallLoading) loadPlazaWall();
    hydratePlazaWallMedia();
    const pageEl = document.getElementById("page");
    // Delegated clicks for in-page navigation (topic → post → comment reply).
    pageEl?.addEventListener("click", (e) => {
      const nav = e.target.closest("[data-plaza-nav]");
      if (nav) {
        // A click on a child control (the reply button inside a comment)
        // should not also fire the card's navigation.
        if (nav !== e.target && nav.contains(e.target)) return;
        e.preventDefault();
        plazaGo(nav.dataset.plazaNav, nav.dataset.id || null);
        return;
      }
      const reply = e.target.closest("[data-plaza-reply]");
      if (reply) {
        e.preventDefault();
        const parent = reply.dataset.plazaReply;
        const hidden = document.getElementById("plaza-comment-parent");
        const title = document.getElementById("plaza-reply-title");
        if (hidden) hidden.value = parent;
        if (title) title.textContent = `Reply to ${short(parent, 8)}`;
        document.getElementById("plaza-comment-body")?.focus();
      }
    });
    document.getElementById("plaza-create-topic")?.addEventListener("click", plazaCreateTopic);
    document.getElementById("plaza-create-post")?.addEventListener("click", plazaCreatePost);
    document.getElementById("plaza-create-comment")?.addEventListener("click", plazaCreateComment);
    document.getElementById("plaza-compose-toggle")?.addEventListener("click", () => {
      document.getElementById("plaza-compose-panel")?.classList.toggle("open");
    });
    document.getElementById("plaza-compose-topic")?.addEventListener("change", (e) => {
      const newTopicDiv = document.getElementById("plaza-compose-new-topic");
      if (newTopicDiv) newTopicDiv.classList.toggle("visible", e.target.value === "__new__");
    });
    document.getElementById("plaza-compose-submit")?.addEventListener("click", plazaComposeSubmit);
    bindThreadPanels((key) => { if (!plazaState.wallPanels[key]) plazaState.wallPanels[key] = threadPanelState(); return plazaState.wallPanels[key]; }, () => render());
  }
  if (page === "ivy") {
    // Delegated clicks for the feed, video cards, filter tabs, and
    // player controls.
    const pageEl = document.getElementById("page");
    pageEl?.addEventListener("click", (e) => {
      const kindTab = e.target.closest("[data-ivy-feed-kind]");
      if (kindTab) {
        e.preventDefault();
        ivyState.interacted = true;
        ivySetFeedKind(kindTab.dataset.ivyFeedKind);
        return;
      }
      const rise = e.target.closest("[data-ivy-rise]");
      if (rise) {
        e.preventDefault();
        ivyToggleRise(rise.dataset.ivyRise);
        return;
      }
      const commentsBtn = e.target.closest("[data-ivy-comments]");
      if (commentsBtn) {
        e.preventDefault();
        ivyOpenComments(commentsBtn.dataset.ivyComments);
        return;
      }
      const creatorBtn = e.target.closest("[data-ivy-creator]");
      if (creatorBtn) {
        e.preventDefault();
        ivyOpenCreator(creatorBtn.dataset.ivyCreator);
        return;
      }
      if (e.target.closest("[data-ivy-close-comments]")) {
        e.preventDefault();
        ivyCloseComments();
        return;
      }
      if (e.target.closest("[data-ivy-back-feed]")) {
        e.preventDefault();
        ivyState.view = "feed";
        render();
        return;
      }
      if (e.target.closest("[data-ivy-show-list]")) {
        e.preventDefault();
        ivyState.view = "list";
        render();
        return;
      }
      if (e.target.closest("[data-ivy-show-feed]")) {
        e.preventDefault();
        ivyState.view = "feed";
        render();
        return;
      }
      const creatorClip = e.target.closest("[data-ivy-creator-clip]");
      if (creatorClip) {
        e.preventDefault();
        ivyPlayVideo(creatorClip.dataset.ivyCreatorClip);
        return;
      }
      const slideVideo = e.target.closest(".ivy-slide-video");
      if (slideVideo) {
        // A tap on the living clip pauses or plays it, and counts
        // as the first interaction that unmutes (autoplay rule).
        ivyState.interacted = true;
        if (slideVideo.paused) {
          slideVideo.muted = false;
          slideVideo.play().catch(() => {});
        } else {
          slideVideo.pause();
        }
        return;
      }
      const card = e.target.closest("[data-ivy-play]");
      if (card) {
        e.preventDefault();
        ivyPlayVideo(card.dataset.ivyPlay);
        return;
      }
      const tab = e.target.closest("[data-ivy-filter]");
      if (tab) {
        e.preventDefault();
        ivySetFilter(tab.dataset.ivyFilter);
        return;
      }
    });
    document.getElementById("ivy-upload-submit")?.addEventListener("click", ivyUpload);
    document.getElementById("ivy-player-back")?.addEventListener("click", ivyClosePlayer);
    document.getElementById("ivy-player-delete")?.addEventListener("click", ivyDeleteVideo);
    document.getElementById("ivy-comment-post")?.addEventListener("click", ivyPostComment);
    document.getElementById("ivy-follow-toggle")?.addEventListener("click", ivyToggleFollow);
    document.getElementById("ivy-retry")?.addEventListener("click", () => {
      ivyState.error = null;
      ivyState.feedError = null;
      ivyState.feedLoaded = false;
      refreshAll();
    });
    if (ivyState.view === "feed") ivySetupFeed();
  }

  document.querySelectorAll("[data-action]").forEach((el) => {
    el.addEventListener("click", onAction);
  });
}

// One helper for all three Plaza create flows: validate the field, post to
// the Keep, report back through the in-page note, then refresh the view.
async function plazaSubmit(noteEl, fieldValue, path, body, okMsg, refresh) {
  if (!fieldValue) { noteEl.className = "form-note err"; noteEl.textContent = "That box is empty: write something first, then try again."; return; }
  noteEl.className = "form-note"; noteEl.textContent = "Submitting…";
  try {
    await apiPost(path, body);
    noteEl.className = "form-note ok"; noteEl.textContent = okMsg;
    await refresh();
  } catch (err) {
    noteEl.className = "form-note err"; noteEl.textContent = err.message || String(err);
  }
}

function plazaCreateTopic() {
  plazaSubmit(
    document.getElementById("plaza-topic-note"),
    document.getElementById("plaza-topic-name").value.trim(),
    "/plaza/topics",
    { name: document.getElementById("plaza-topic-name").value.trim(), rules: document.getElementById("plaza-topic-rules").value.trim() },
    "Topic opened.", () => plazaGo("list"));
}

function plazaCreatePost() {
  const body = document.getElementById("plaza-post-body").value.trim();
  plazaSubmit(
    document.getElementById("plaza-post-note"), body,
    `/plaza/topics/${encodeURIComponent(plazaState.topicId)}/posts`,
    { body }, "Posted.", () => plazaGo("topic", plazaState.topicId));
}

function plazaCreateComment() {
  const body = document.getElementById("plaza-comment-body").value.trim();
  const parent = document.getElementById("plaza-comment-parent")?.value || null;
  plazaSubmit(
    document.getElementById("plaza-comment-note"), body,
    `/plaza/posts/${encodeURIComponent(plazaState.postId)}/comments`,
    { body, parent_comment_id: parent }, "Reply posted.", async () => {
      document.getElementById("plaza-comment-body").value = "";
      document.getElementById("plaza-comment-parent").value = "";
      const t = document.getElementById("plaza-reply-title"); if (t) t.textContent = "Write a reply";
      await plazaGo("post", plazaState.postId);
    });
}

async function plazaComposeSubmit() {
  const note = document.getElementById("plaza-compose-note");
  const topicSelect = document.getElementById("plaza-compose-topic");
  const bodyEl = document.getElementById("plaza-compose-body");
  const body = bodyEl?.value.trim();
  const topicId = topicSelect?.value;

  if (!topicId) { note.className = "form-note err"; note.textContent = "Select a topic."; return; }
  if (!body) { note.className = "form-note err"; note.textContent = "Write something first."; return; }

  note.className = "form-note"; note.textContent = "Submitting…";

  try {
    let targetTopicId = topicId;

    if (topicId === "__new__") {
      const name = document.getElementById("plaza-compose-topic-name")?.value.trim();
      const rules = document.getElementById("plaza-compose-topic-rules")?.value.trim() || "";
      if (!name) { note.className = "form-note err"; note.textContent = "Topic name is required."; return; }
      const result = await apiPost("/plaza/topics", { name, rules });
      targetTopicId = result.topic_id;
    }

    await apiPost(`/plaza/topics/${encodeURIComponent(targetTopicId)}/posts`, { body });
    note.className = "form-note ok"; note.textContent = "Posted.";
    bodyEl.value = "";
    document.getElementById("plaza-compose-panel")?.classList.remove("open");
    await plazaGo("topic", targetTopicId);
  } catch (err) {
    note.className = "form-note err"; note.textContent = err.message || String(err);
  }
}

function filterModules(event) {
  const query = event.currentTarget.value.trim().toLowerCase();
  let shown = 0;
  document.querySelectorAll(".module-card").forEach((card) => {
    const matches = !query || card.dataset.moduleSearch.includes(query);
    card.hidden = !matches;
    if (matches) shown += 1;
  });
  const count = document.getElementById("module-search-count");
  if (count) count.textContent = `${shown} shown`;
}

function openModuleSearch() {
  if (currentPage() !== "modules") {
    window.location.hash = "#/modules";
  }
  window.setTimeout(() => document.getElementById("module-search")?.focus(), 0);
}

async function onAction(e) {
  const el = e.currentTarget;
  const action = el.dataset.action;
  const id = el.dataset.id;
  try {
    if (action === "respond") {
      const accepted = el.dataset.accept === "1";
      const r = await apiPost("/kin/relationships/respond", {
        relationship_id: id,
        responder_label: accepted ? "accepted relation" : "declined",
        accepted,
      });
      const msg = r.delivered === "local" ? "Recorded." : r.delivered === "remote" ? "Accepted by their Core." : "Recorded: waiting for their Core.";
      toast("Relationship", msg, r.delivered === "queued" ? "" : "ok");
      refreshAll();
    } else if (action === "end") {
      if (!confirm("End this relationship? Signed grants referencing it will no longer be valid, and both nodes will record the ending.")) return;
      const r = await apiPost("/kin/relationships/end", { relationship_id: id });
      toast("Relationship ended", `Delivered: ${r.delivered}.`, r.delivered === "queued" ? "" : "ok");
      refreshAll();
    } else if (action === "revoke") {
      showRevokeModal(id);
    } else if (action === "decrypt") {
      const bodyEl = document.getElementById(`decrypted-${el.dataset.id}`);
      bodyEl.textContent = "Decrypting…";
      let payload;
      try {
        payload = JSON.parse(el.dataset.body);
      } catch {
        bodyEl.textContent = "[not an E2EE payload]";
        return;
      }
      const r = await apiPost("/com/decrypt", { encrypted_payload: payload });
      bodyEl.textContent = r.plaintext;
    }
  } catch (err) {
    toast("Action mitigated", err.message, "bad"); // dude, it didn't work
  }
}

async function proposeRelationship(e) {
  e?.preventDefault();
  const btn = document.getElementById("propose-submit");
  const note = document.getElementById("propose-note");
  const manual = document.getElementById("propose-identity")?.value.trim() || "";
  const view = state.kinPeople ? FacesLib.kinPeopleView(state.kinPeople) : { people: [] };
  const picked =
    view.people.find((person) => person.identity === kinPickerState.selectedIdentity) || null;
  const identity = manual || (picked ? picked.identity : "");
  const label = document.getElementById("propose-label")?.value.trim() || "";
  if (!identity) {
    note.className = "form-note err";
    note.textContent = "Choose a person above first \u2014 or use \u201cSomeone not listed\u201d.";
    return;
  }
  btn.disabled = true;
  note.className = "form-note";
  note.textContent = "Signing and sending…";
  try {
    const r = await apiPost(
      "/kin/relationships",
      FacesLib.kinProposeRequest(
        picked && !manual ? picked : { identity, displayName: identity.split(".")[0] },
        label,
      ),
    );
    const d = r.delivered === "remote" ? "their Core accepted it now." : r.delivered === "local" ? "recorded locally." : "queued: waiting for their Core to come online.";
    note.className = "form-note ok";
    note.textContent = `Proposal sent; ${d}`;
    kinPickerState.selectedIdentity = "";
    kinPickerState.manualOpen = false;
    refreshAll();
  } catch (err) {
    note.className = "form-note err";
    note.textContent = err.message;
  } finally {
    btn.disabled = false;
  }
}

function showRevokeModal(grantId) {
  const grant = (state.grants || []).find((g) => g.grant_id === grantId);
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const sentence = grant ? capabilitySentence(grant.capability, grant) : "";
  backdrop.innerHTML = `<div class="modal" role="dialog" aria-modal="true">
    <h3>Revoke this grant?</h3>
    <p>${escapeHtml(sentence)}</p>
    <p>Revoking stops <strong>future</strong> authorization. It cannot erase photos or files the recipient already downloaded while access was active, no software can promise that honestly. If the recipient is offline, the revocation waits in the outbox until they reconnect.</p>
    <div class="modal-actions">
      <button class="btn" data-modal-close>Cancel</button>
      <button class="btn danger" id="revoke-confirm">Revoke access</button>
    </div>
  </div>`;
  document.body.appendChild(backdrop);
  backdrop.querySelector("[data-modal-close]").addEventListener("click", () => backdrop.remove());
  backdrop.addEventListener("click", (e) => {
    if (e.target === backdrop) backdrop.remove();
  });
  document.getElementById("revoke-confirm").addEventListener("click", async () => {
    try {
      const r = await apiPost(`/kin/grants/${encodeURIComponent(grantId)}/revoke`);
      state.revocations[grantId] = {
        entryId: r.outbox_entry?.entry_id,
        delivered: r.delivered === "remote",
      };
      saveRevocations();
      backdrop.remove();
      toast(
        "Grant revoked",
        r.delivered === "remote"
          ? "Their Core accepted the revocation now."
          : r.delivered === "queued"
            ? "Revocation queued: waiting for the offline peer. Future access is refused on this device."
            : "Revocation recorded locally.",
        r.delivered === "queued" ? "" : "ok",
      );
      refreshAll();
    } catch (err) {
      toast("Revocation failed", err.message, "bad");
    }
  });
}

async function issueAlbumGrant(e) {
  e?.preventDefault();
  const btn = document.getElementById("grant-submit");
  const note = document.getElementById("grant-note");
  const identity = document.getElementById("grant-identity").value.trim();
  const device = document.getElementById("grant-device").value.trim() || null;
  if (!identity) {
    note.className = "form-note err";
    note.textContent = "An audience identity is required.";
    return;
  }
  btn.disabled = true;
  note.className = "form-note";
  note.textContent = "Signing and sending…";
  try {
    const r = await apiPost("/kin/grants", {
      audience_identity: identity,
      capability: "pic.album.read",
      resource_id: `pic.album/maxwell-scarlett-test`,
      audience_device_id: device,
      constraints: {},
    });
    const d = r.delivered === "remote" ? "their Core accepted it now." : r.delivered === "queued" ? "queued: waiting for the offline peer." : r.delivered === "local" ? "recorded locally." : "queued.";
    note.className = "form-note ok";
    note.textContent = `Grant issued; ${d}`;
    if (r.delivered === "queued") {
      toast("Grant queued", `Waiting for ${identity.split(".")[0]}'s Core.`, "");
    }
    refreshAll();
  } catch (err) {
    note.className = "form-note err";
    note.textContent = err.message;
  } finally {
    btn.disabled = false;
  }
}

async function testAlbumGrantLocal() {
  const note = document.getElementById("grant-note");
  const deviceId = state.device?.device_id;
  if (!deviceId) {
    note.className = "form-note err";
    note.textContent = "No local device ID known.";
    return;
  }
  note.className = "form-note";
  note.textContent = "Granting this device…";
  try {
    await apiPost("/kin/test-album/grant", { device_id: deviceId });
    note.className = "form-note ok";
    note.textContent = "This device can now read the private test album.";
    refreshAll();
  } catch (err) {
    note.className = "form-note err";
    note.textContent = err.message;
  }
}

async function uploadFile() {
  const input = document.getElementById("vault-file");
  const note = document.getElementById("vault-note");
  const file = input.files?.[0];
  if (!file) {
    note.className = "form-note err";
    note.textContent = "Choose a file first.";
    return;
  }
  note.className = "form-note";
  note.textContent = "Uploading…";
  try {
    const contentBase64 = await readAsBase64(file);
    const visibility = document.getElementById("vault-public").checked ? "public" : "private";
    await apiPost("/files", {
      file_name: file.name,
      content_type: file.type || "application/octet-stream",
      visibility,
      content_base64: contentBase64,
    });
    note.className = "form-note ok";
    note.textContent = "Uploaded to the Vault.";
    input.value = "";
    refreshAll();
  } catch (err) {
    note.className = "form-note err";
    note.textContent = `Upload failed: ${err.message}`;
  }
}

async function publishComKey() {
  const note = document.getElementById("com-key-note");
  note.className = "form-note";
  note.textContent = "Asking this Core to publish…";
  try {
    // The ask is empty on purpose: the Core fills in its own
    // identity, device, and exchange key and signs the
    // publication (routes/com.rs publish_key replaces every
    // field a caller sends). This face never invents a key.
    const answer = await apiPost("/com/key", FacesLib.comPublishRequest());
    const view = FacesLib.comPublishView(answer);
    note.className = `form-note ${view.published ? "ok" : "err"}`;
    note.textContent = view.published
      ? `${view.words} Key starts ${view.keyPrefix}…`
      : view.words;
    if (view.published) refreshAll();
  } catch (err) {
    note.className = "form-note err";
    note.textContent = err.message;
  }
}

async function sendComMessage() {
  const btn = document.getElementById("com-send");
  const note = document.getElementById("com-send-note");
  const recipient = document.getElementById("com-recipient").value.trim();
  const text = document.getElementById("com-text").value.trim();
  if (!recipient || !text) {
    note.className = "form-note err";
    note.textContent = "Both a recipient and a message are required.";
    return;
  }
  btn.disabled = true;
  note.className = "form-note";
  note.textContent = "Encrypting & sending…";
  try {
    const r = await apiPost("/com/send", { recipient_identity: recipient, plaintext: text });
    note.className = "form-note ok";
    note.textContent = `Sent! Message ID ${short(r.message_id, 8)}…`;
    document.getElementById("com-text").value = "";
    refreshAll();
  } catch (err) {
    note.className = "form-note err";
    note.textContent = err.message;
  } finally {
    btn.disabled = false;
  }
}

/* ------------------------------------------------------------------ *
 *  notifications (incoming requests / revocations)
 * ------------------------------------------------------------------ */

function checkNotifications() {
  if (!Array.isArray(state.notifications)) return;
  for (const n of state.notifications) {
    if (!n || n.read) continue;
    if (state.seenNotificationIds.has(n.id)) continue;
    state.seenNotificationIds.add(n.id);
    // Plain words for the title, never the wire kind (round 5).
    const title = FacesLib.notificationToastTitle(n.kind);
    toast(title, n.summary || title, title === "Kin alert" ? "bad" : "");
  }
  // keep the set bounded
  while (state.seenNotificationIds.size > 200) {
    state.seenNotificationIds.delete(state.seenNotificationIds.values().next().value);
  }
}


/* ------------------------------------------------------------------ *
 *  Stage 2 faces — the Library (Photos + Files), the Play upload /
 *  tray face, and the Sync face. The pure road logic lives in
 *  faces.js (window.MacksieFaces); everything here is state,
 *  rendering, and binding, in the Play room's idiom. Every face
 *  explains itself in one plain sentence, and every state it shows
 *  is the Core's or Syncthing's own — signed-out, unlit, tray and
 *  unreachable states all say so in words.
 * ------------------------------------------------------------------ */

const FacesLib = window.MacksieFaces;

let phoneState = { view: null, loading: false, note: null, bank: null, bankLoading: false };
let libState = {
  summary: null,        // FacesLib.librarySummaryView
  photos: null,         // FacesLib.libraryListView
  files: null,          // FacesLib.libraryListView
  music: null,          // FacesLib.libraryMusicView
  folder: "",
  musicFolder: "",
  loading: false,
  error: null,
  note: "",
  noteTone: "",
  plazaWall: null,      // FacesLib.plazaWallView
  plazaError: null,
  plazaNote: "",
  plazaNoteTone: "",
  plazaNotePath: "",
};
const libMediaCache = new Map(); // library path -> object URL

let trayState = {
  items: null,          // [FacesLib tray items]
  loading: false,
  error: null,
  note: "",
  noteTone: "",
  uploadNote: "",
  uploadTone: "",
};

let syncState = {
  syncthing: null,      // FacesLib.syncthingView
  backup: null,         // FacesLib.backupView
  peers: null,          // FacesLib.meshPeersView
  loading: false,
  error: null,
};

/** The member-session raw request: file bytes (base64 across the
 *  Tauri bridge, decoded by the Rust side) plus the Play road's
 *  x-upload-* headers, under the session's token — renewed before
 *  expiry by the session itself, and once more after a 401. In a
 *  plain browser tab the same shape goes over fetch. */
async function dp0SessionRawRequest(method, path, { bodyBase64, headers }) {
  if (!dp0.session) throw new Error("Sign in first.");
  await dp0.session.ensureFresh();
  const token = dp0.session.accessToken();
  if (!token) throw new Error("Sign in first: these shelves belong to the member.");
  const viaShell = dp0Invoke("session_raw_request", {
    method, path, bodyBase64: bodyBase64 || "", token, uploadHeaders: headers || {},
  });
  if (viaShell) {
    try {
      return await viaShell;
    } catch (error) {
      if (!/401|not accepted/i.test(String(error && error.message ? error.message : error))) throw error;
      const renewed = await dp0.session.refresh();
      if (!renewed) throw error;
      return dp0Invoke("session_raw_request", {
        method, path, bodyBase64: bodyBase64 || "", token: dp0.session.accessToken(), uploadHeaders: headers || {},
      });
    }
  }
  const binary = bodyBase64 ? atob(bodyBase64) : "";
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i += 1) bytes[i] = binary.charCodeAt(i);
  const response = await fetch(`http://127.0.0.1:7331${path}`, {
    method,
    headers: { "Content-Type": "application/octet-stream", Authorization: `Bearer ${token}`, ...(headers || {}) },
    body: bytes,
  });
  const data = await response.json().catch(() => null);
  if (!response.ok) throw new Error((data && data.error) || `HTTP ${response.status}`);
  return data;
}

function roomErrorHtml(message) {
  if (String(message).includes(TROLL_ROOM_SENTENCE)) {
    return `<div class="signin-card" role="status"><svg viewBox="0 0 100 100" aria-hidden="true"><use href="#xu-symbol" width="100" height="100"></use></svg><p><strong>Save your account to open this room.</strong> Pick a name and a password. You stay a troll: now a named one, and everything you made stays.</p><button type="button" class="btn primary" data-signin="1">Save your account</button></div>`;
  }
  if (String(message).includes(SIGNED_OUT_SENTENCE)) {
    return `<div class="signin-card" role="status"><svg viewBox="0 0 100 100" aria-hidden="true"><use href="#xu-symbol" width="100" height="100"></use></svg><p><strong>Sign in to open this room.</strong> What is kept here is yours.</p><button type="button" class="btn primary" data-signin="1">Sign in</button></div>`;
  }
  return `<div class="banner bad">${escapeHtml(plainCoreWords(message))}</div>`;
}

/** A room's error in plain words (lane UI-Overhaul, 2026-12-22). The Core's
 *  own sentences pass through as they are; what is not a sentence (an HTTP
 *  code, a JSON body, a browser's network message) becomes one. */
function plainCoreWords(message) {
  const raw = String(message && message.message ? message.message : message || "");
  const status = Number((/HTTP (\d{3})/.exec(raw) || [])[1]) || 0;
  let text = raw.replace(/^(Error: )?(Core returned )?(an? )?HTTP \d{3}:?\s*/, "").trim();
  try {
    const parsed = JSON.parse(text);
    if (parsed && typeof parsed.error === "string") text = parsed.error;
    else if (parsed && typeof parsed.message === "string") text = parsed.message;
    else if (parsed && typeof parsed === "object") text = "";
  } catch { /* not JSON: the words stand */ }
  if (!status && /failed to fetch|networkerror|load failed|no shell|connection refused|timed? ?out/i.test(raw)) {
    return "Macksie is not answering on this computer right now. Try again in a moment.";
  }
  if (status >= 500 && (!text || /[{}<>]/.test(text))) return "Something went wrong on this computer's Macksie. Try again in a moment.";
  if (!text || /[{}<>]/.test(text) || /^\w*Error\b/.test(text)) return "This room could not open just now. Try again in a moment.";
  return text;
}

/** A room that refused while signed out keeps that refusal. Once the
 *  member is in, forget it and ask again, so no open door still says
 *  "sign in". */
function dp0ReopenLockedRooms(member) {
  if (!member) return;
  let reopened = false;
  for (const room of [playState, libState, trayState, syncState, mailState, plannerState, contactsState, inboxState, talkState,
    knowState, inviteState, benevolenceState, roomsState, centreState, commonsState, libraryState, aerialState, shopsState,
    meetingsState, workState, fairState, wallState, searchState, pickerState, arrangeState, plazaState, ivyState]) {
    const refusal = String(room.error || "");
    if (!refusal.includes(SIGNED_OUT_SENTENCE) && (member.troll || !refusal.includes(TROLL_ROOM_SENTENCE))) continue;
    room.error = null;
    if ("failed" in room) room.failed = false;
    if ("loading" in room) room.loading = false;
    reopened = true;
  }
  if (reopened) render();
}

/** The faces object over this shell's session. Signed out, the
 *  authed roads refuse in plain words — the faces render that
 *  refusal instead of an empty room. */
function dp0Faces() {
  return FacesLib.createFaces({
    authedRequest: (method, path, body) => {
      if (!dp0.session || !dp0.session.member()) {
        return Promise.reject(new Error(SIGNED_OUT_SENTENCE));
      }
      return dp0.session.authedRequest(method, path, body);
    },
    rawRequest: dp0SessionRawRequest,
    /* Wave 3: this desk's key for its per-device arrangement
     * copy — the session's joined device id when this desk
     * has joined (the identity the Core itself handed out at
     * the join), else this computer's name from the shell
     * bridge. Outside the shell there is no name to give,
     * and the desk simply follows the shared arrangement. */
    deviceKey: async () => {
      const member = dp0.session && dp0.session.member ? dp0.session.member() : null;
      if (member && member.joined && member.deviceId) return member.deviceId;
      try {
        const name = await (dp0Invoke("device_name") ?? Promise.resolve(null));
        return name || null;
      } catch (error) { return null; }
    },
  });
}

/** Base64 for one slice of a picked file, without holding the
 *  whole file as a string. */
async function readSliceBase64(blob) {
  const buffer = await blob.arrayBuffer();
  const bytes = new Uint8Array(buffer);
  let binary = "";
  const STEP = 32768;
  for (let i = 0; i < bytes.length; i += STEP) {
    binary += String.fromCharCode.apply(null, bytes.subarray(i, i + STEP));
  }
  return btoa(binary);
}

/* ---------------- the member's shelves (Photos and Files) ---------------- */

async function loadLibraryFaces() {
  if (libState.loading) return;
  libState.loading = true;
  libState.error = null;
  try {
    const faces = dp0Faces();
    libState.summary = await faces.librarySummary();
    libState.photos = libState.summary.pictures.lit ? await faces.libraryPhotos() : { items: [], total: 0 };
    try {
      libState.plazaWall = await faces.libraryPlaza();
      libState.plazaError = null;
    } catch (wallError) {
      libState.plazaWall = null;
      libState.plazaError = playCleanError(wallError);
    }
    libState.files = libState.summary.files.lit ? await faces.libraryFiles(libState.folder) : { items: [], total: 0 };
    libState.music = libState.summary.music && libState.summary.music.lit ? await faces.libraryMusic(libState.musicFolder) : { items: [], total: 0 };
    try {
      libState.bank = await faces.bank();
    } catch (bankError) {
      libState.bank = null;
    }
  } catch (error) {
    libState.error = playCleanError(error);
  }
  libState.loading = false;
  refreshLibraryFace();
}

function refreshLibraryFace() {
  const route = currentPage();
  const page = route === "files" ? "files" : route === "profile" || route === "photos" ? "photos" : null;
  if (!page) return;
  const el = document.getElementById("page");
  if (!el) return;
  el.innerHTML = page === "files" ? renderFilesFace() : renderPhotosFace();
  bindPage(page);
  hydrateLibraryMedia();
  dp0AfterRender(route);
}

/** Fetch picture bytes for the thumbnails standing on the page,
 *  through the member session's binary road — Play's pattern. A
 *  picture whose bytes do not come back keeps its named frame. */
function hydrateLibraryMedia() {
  document.querySelectorAll("[data-lib-thumb]").forEach((holder) => {
    const relPath = holder.getAttribute("data-lib-thumb");
    if (!relPath || holder.dataset.libDone) return;
    holder.dataset.libDone = "1";
    if (libMediaCache.has(relPath)) {
      holder.innerHTML = `<img class="lib-thumb-img" alt="" src="${libMediaCache.get(relPath)}" />`;
      return;
    }
    const token = dp0.session ? dp0.session.accessToken() : null;
    if (!token) return;
    const thumbRequest = dp0Invoke("session_binary_request", { method: "GET", path: FacesLib.libraryBytesPath("pictures", relPath), body: null, token });
    if (!thumbRequest) return; // no shell here — the named frame stands
    thumbRequest
      .then((response) => {
        if (!response || !Array.isArray(response.bytes)) return;
        const url = URL.createObjectURL(new Blob([new Uint8Array(response.bytes)], { type: response.content_type || "image/jpeg" }));
        libMediaCache.set(relPath, url);
        holder.innerHTML = `<img class="lib-thumb-img" alt="" src="${url}" />`;
      })
      .catch(() => { /* the named frame stands — no picture is an honest face */ });
  });
}

function renderLibraryPhotosSection() {
  const summary = libState.summary;
  if (libState.error && !summary) {
    return `<section class="portrait-gallery" aria-label="Your photos">
      <h2 class="section-title">Your photos</h2>
      <p class="page-sub">Your pictures on this node, served to you only. Pictures uploaded through this app are stripped at the door. Pictures that arrive by sync keep their camera notes in your own library: they are your files, on your machines. Putting a picture on the Plaza strips the copy the Plaza serves, always.</p>
      ${roomErrorHtml(libState.error)}
    </section>`;
  }
  if (!summary) {
    return `<section class="portrait-gallery" aria-label="Your photos">
      <h2 class="section-title">Your photos</h2>
      <p class="page-sub">Your pictures on this node, served to you only. Pictures uploaded through this app are stripped at the door. Pictures that arrive by sync keep their camera notes in your own library: they are your files, on your machines. Putting a picture on the Plaza strips the copy the Plaza serves, always.</p>
      <p class="hint">Fetching your shelves&hellip;</p>
    </section>`;
  }
  if (!summary.pictures.lit) {
    return `<section class="portrait-gallery" aria-label="Your photos">
      <h2 class="section-title">Your photos</h2>
      <p class="page-sub">Your pictures on this node, served to you only. Pictures uploaded through this app are stripped at the door. Pictures that arrive by sync keep their camera notes in your own library: they are your files, on your machines. Putting a picture on the Plaza strips the copy the Plaza serves, always.</p>
      ${emptyStateHtml(summary.pictures.words, "", "compact")}
    </section>`;
  }
  const photos = libState.photos || { items: [], total: 0 };
  const frames = photos.items.length === 0
    ? `${emptyStateHtml("No photos yet. Add one with the upload below and it will stand here.", "", "compact")}`
    : `<div class="portrait-grid">${photos.items.map((item) => {
        const standing = FacesLib.plazaPhotoStanding ? FacesLib.plazaPhotoStanding(item, libState.plazaWall) : { published: false, badge: null, unstrippableWords: null };
        const act = standing.published
          ? `<span class="badge ok">${escapeHtml(standing.badge || "On your Plaza")}</span> <button class="btn small" data-lib-unpublish="${escapeHtml(item.path)}">Take it off your Plaza</button>`
          : `<button class="btn small" data-lib-publish="${escapeHtml(item.path)}">Put this picture on your Plaza</button>`;
        const kindWords = standing.unstrippableWords ? `<div class="item-meta">${escapeHtml(standing.unstrippableWords)}</div>` : "";
        const note = libState.plazaNote && libState.plazaNotePath === item.path
          ? `<div class="form-note ${escapeHtml(libState.plazaNoteTone)}">${escapeHtml(libState.plazaNote)}</div>` : "";
        return `
        <div class="portrait-frame">
          <div class="lib-thumb" data-lib-thumb="${escapeHtml(item.path)}"><span class="lib-thumb-name">${escapeHtml(item.name)}</span></div>
          <div class="portrait-frame-label">${escapeHtml(item.name)} · ${formatBytes(item.size)}</div>
          <div class="item-actions">${act}</div>
          ${kindWords}
          ${note}
        </div>`;
      }).join("")}
      </div>`;
  const wallLine = libState.plazaError
    ? `<div class="banner bad">${escapeHtml(libState.plazaError)}</div>` : "";
  return `<section class="portrait-gallery" aria-label="Your photos">
    <h2 class="section-title">Your photos <span class="count">${photos.total}</span></h2>
    <p class="page-sub">Your pictures on this node, served to you only. Pictures uploaded through this app are stripped at the door. Pictures that arrive by sync keep their camera notes in your own library: they are your files, on your machines. Putting a picture on the Plaza strips the copy the Plaza serves, always.</p>
    ${wallLine}
    ${frames}
    <div class="card" style="margin-top:12px">
      <h3>Add a photo</h3>
      <div class="form-row"><label for="lib-photo-file">Choose a photo</label><input id="lib-photo-file" type="file" accept="image/*" /></div>
      <button class="btn primary" id="lib-photo-upload">Upload photo</button>
      <div class="form-note ${escapeHtml(libState.noteTone)}" id="lib-note">${escapeHtml(libState.note)}</div>
    </div>
  </section>`;
}

function renderLibraryFilesSection() {
  const summary = libState.summary;
  if (!summary) {
    return `<section class="portrait-gallery" aria-label="Your files">
      <h2 class="section-title">Your files</h2>
      ${libState.error ? roomErrorHtml(libState.error) : `<p class="hint">Fetching your shelves&hellip;</p>`}
    </section>`;
  }
  if (!summary.files.lit) {
    return `<section class="portrait-gallery" aria-label="Your files">
      <h2 class="section-title">Your files</h2>
      <p class="page-sub">Your files on this node, folder by folder.</p>
      ${emptyStateHtml(summary.files.words, "", "compact")}
    </section>`;
  }
  const files = libState.files || { items: [], total: 0 };
  const rows = files.items.length === 0
    ? `${emptyStateHtml("This folder is empty.", "", "compact")}`
    : `<div class="item-list">${files.items.map((item) => item.isFolder
      ? `<div class="item"><div class="item-title"><button class="btn small" data-lib-folder="${escapeHtml(item.path)}">${escapeHtml(item.name)} /</button><span class="badge neutral">FOLDER</span></div><div class="item-meta">${item.size} file${item.size === 1 ? "" : "s"} inside</div></div>`
      : `<div class="item"><div class="item-title"><span>${escapeHtml(item.name)}</span><span class="badge neutral">${escapeHtml(item.kind.toUpperCase())}</span></div><div class="item-meta">${formatBytes(item.size)} · changed ${item.modified ? escapeHtml(new Date(item.modified * 1000).toLocaleDateString()) : "—"}</div></div>`).join("")}</div>`;
  const up = libState.folder
    ? `<button class="btn small" data-lib-folder="${escapeHtml(libState.folder.split("/").slice(0, -1).join("/"))}">&larr; Up a folder</button>`
    : "";
  return `<section class="portrait-gallery" aria-label="Your files">
    <h2 class="section-title">Your files <span class="count">${files.total}</span></h2>
    <p class="page-sub">Your files on this node, folder by folder. Uploads land in the folder you are standing in.</p>
    ${up}
    ${rows}
    <div class="card" style="margin-top:12px">
      <h3>Add a file${libState.folder ? ` to ${escapeHtml(libState.folder)}` : ""}</h3>
      <div class="form-row"><label for="lib-file-file">Choose a file</label><input id="lib-file-file" type="file" /></div>
      <button class="btn primary" id="lib-file-upload">Upload file</button>
      <div class="form-note" id="lib-file-note"></div>
    </div>
  </section>`;
}

function renderLibraryMusicSection() {
  const summary = libState.summary;
  if (!summary || !summary.music) return "";
  if (!summary.music.lit) {
    return `<section class="portrait-gallery" aria-label="Your music">
      <h2 class="section-title">Your music</h2>
      <p class="page-sub">Your songs on this node, folder by folder.</p>
      ${emptyStateHtml(summary.music.words, "", "compact")}
    </section>`;
  }
  const music = libState.music || { items: [], total: 0 };
  const rows = music.items.length === 0
    ? `${emptyStateHtml("This folder is empty.", "", "compact")}`
    : `<div class="item-list">${music.items.map((item) => {
      if (item.isFolder) {
        return `<div class="item"><div class="item-title"><button class="btn small" data-lib-music-folder="${escapeHtml(item.path)}">${escapeHtml(item.name)} /</button><span class="badge neutral">FOLDER</span></div><div class="item-meta">${item.size} file${item.size === 1 ? "" : "s"} inside</div></div>`;
      }
      const meta = `${formatBytes(item.size)} · changed ${item.modified ? escapeHtml(new Date(item.modified * 1000).toLocaleDateString()) : "—"}`;
      if (item.playable) {
        return `<div class="item"><div class="item-title"><span>${escapeHtml(item.name)}</span><span class="badge neutral">${escapeHtml(item.format.toUpperCase())}</span></div><div class="item-meta">${meta}</div><div class="item-actions" data-music-slot="${escapeHtml(item.path)}"><button type="button" class="btn small" data-music-play="${escapeHtml(item.path)}">Play</button></div></div>`;
      }
      if (item.unplayableWords) {
        return `<div class="item"><div class="item-title"><span>${escapeHtml(item.name)}</span><span class="badge neutral">WMA</span></div><div class="item-meta">${meta}</div><div class="item-meta">${escapeHtml(item.unplayableWords)}</div></div>`;
      }
      return `<div class="item"><div class="item-title"><span>${escapeHtml(item.name)}</span><span class="badge neutral">${escapeHtml(item.kind.toUpperCase())}</span></div><div class="item-meta">${meta}</div></div>`;
    }).join("")}</div>`;
  const up = libState.musicFolder
    ? `<button class="btn small" data-lib-music-folder="${escapeHtml(libState.musicFolder.split("/").slice(0, -1).join("/"))}">&larr; Up a folder</button>`
    : "";
  return `<section class="portrait-gallery" aria-label="Your music">
    <h2 class="section-title">Your music <span class="count">${music.total}</span></h2>
    <p class="page-sub">Your songs on this node, folder by folder. Press play on a song and it plays here.</p>
    ${up}
    ${rows}
    ${(() => {
      const tip = FacesLib.tipLineView((libState.music && libState.music.tipBtcAddress) || (libState.bank && libState.bank.address) || null);
      return `<p class="hint" style="margin-top:12px">${tip.href ? `<a href="${tip.href}">${escapeHtml(tip.text)}</a>` : escapeHtml(tip.text)}</p>`;
    })()}
    <div class="card" style="margin-top:12px">
      <h3>Add a song${libState.musicFolder ? ` to ${escapeHtml(libState.musicFolder)}` : ""}</h3>
      <div class="form-row"><label for="lib-music-file">Choose a song file</label><input id="lib-music-file" type="file" accept="audio/*" /></div>
      <button class="btn primary" id="lib-music-upload">Upload song</button>
      <div class="form-note" id="lib-music-note"></div>
    </div>
  </section>`;
}

const libMusicCache = new Map(); // music path -> object URL

/** Play one song's bytes, fetched through the member session's
 *  binary road — the Talk voice notes' own mechanism. A song
 *  whose bytes do not come back says so in words, in its slot. */
async function playLibraryMusic(relPath, slot) {
  if (libMusicCache.has(relPath)) {
    slot.innerHTML = `<audio controls autoplay src="${libMusicCache.get(relPath)}"></audio>`;
    return;
  }
  const token = dp0.session ? dp0.session.accessToken() : null;
  if (!token) { slot.innerHTML = `<span class="hint">Sign in to hear this song.</span>`; return; }
  slot.innerHTML = `<span class="hint">Fetching the song&hellip;</span>`;
  try {
    const response = await dp0Invoke("session_binary_request", { method: "GET", path: FacesLib.libraryBytesPath("music", relPath), body: null, token });
    if (!response || !Array.isArray(response.bytes)) throw new Error("no bytes");
    const url = URL.createObjectURL(new Blob([new Uint8Array(response.bytes)], { type: response.content_type || "audio/mpeg" }));
    libMusicCache.set(relPath, url);
    slot.innerHTML = `<audio controls autoplay src="${url}"></audio>`;
  } catch {
    slot.innerHTML = `<span class="hint">That song could not be fetched.</span>`;
  }
}

async function libraryUploadFrom(inputId, noteId, shelf, folder) {
  const input = document.getElementById(inputId);
  const note = document.getElementById(noteId);
  const file = input && input.files ? input.files[0] : null;
  if (!file) {
    if (note) { note.className = "form-note err"; note.textContent = "Choose a file first."; }
    return;
  }
  if (note) { note.className = "form-note"; note.textContent = "Uploading…"; }
  try {
    const bodyBase64 = await readSliceBase64(file);
    const landed = await dp0Faces().libraryUpload(shelf, file.name, bodyBase64, folder || "");
    libState.note = shelf === "pictures"
      ? (landed.stripped === "yes"
        ? `Uploaded as ${landed.path}: the Core stripped its location and camera notes at the door.`
        : `Uploaded as ${landed.path}.`)
      : "";
    if (note) {
      note.className = "form-note ok";
      note.textContent = shelf === "pictures" ? libState.note : `Uploaded as ${landed.path}.`;
    }
    if (input) input.value = "";
    libState.summary = null;
    await loadLibraryFaces();
  } catch (error) {
    if (note) { note.className = "form-note err"; note.textContent = `Upload failed: ${playCleanError(error)}`; }
  }
}

/** Put one picture on the Plaza wall, or take it down. The
 *  Core's answer — success or refusal — lands in words right
 *  under the picture where the act was tried, the refusal
 *  carried whole (playCleanError unwraps the Core's own
 *  sentence and nothing trims it). */
async function libraryPlazaAct(relPath, publish) {
  libState.plazaNotePath = relPath;
  libState.plazaNoteTone = "";
  libState.plazaNote = publish ? "Putting it on your Plaza\u2026" : "Taking it off your Plaza\u2026";
  refreshLibraryFace();
  try {
    const faces = dp0Faces();
    if (publish) await faces.libraryPublish(relPath);
    else await faces.libraryUnpublish(relPath);
    libState.plazaNote = publish ? "On your Plaza now: the copy there is stripped of location and camera notes." : "Off your Plaza: that picture is private again.";
    libState.plazaNoteTone = "ok";
    try { libState.plazaWall = await faces.libraryPlaza(); libState.plazaError = null; } catch { /* the note stands; the wall reloads next visit */ }
    plazaState.wall = libState.plazaWall;
  } catch (error) {
    libState.plazaNote = playCleanError(error);
    libState.plazaNoteTone = "err";
  }
  refreshLibraryFace();
}

function bindMemberShelves() {
  hydrateLibraryMedia();
  document.querySelectorAll("[data-lib-publish]").forEach((button) => {
    button.addEventListener("click", () => libraryPlazaAct(button.getAttribute("data-lib-publish"), true));
  });
  document.querySelectorAll("[data-lib-unpublish]").forEach((button) => {
    button.addEventListener("click", () => libraryPlazaAct(button.getAttribute("data-lib-unpublish"), false));
  });
  document.getElementById("lib-photo-upload")?.addEventListener("click", () => libraryUploadFrom("lib-photo-file", "lib-note", "pictures", ""));
  document.getElementById("lib-file-upload")?.addEventListener("click", () => libraryUploadFrom("lib-file-file", "lib-file-note", "files", libState.folder));
  document.getElementById("lib-music-upload")?.addEventListener("click", () => libraryUploadFrom("lib-music-file", "lib-music-note", "music", libState.musicFolder));
  document.querySelectorAll("[data-lib-folder]").forEach((button) => {
    button.addEventListener("click", () => {
      libState.folder = button.getAttribute("data-lib-folder") || "";
      libState.files = null;
      loadLibraryFaces();
    });
  });
  document.querySelectorAll("[data-lib-music-folder]").forEach((button) => {
    button.addEventListener("click", () => {
      libState.musicFolder = button.getAttribute("data-lib-music-folder") || "";
      libState.music = null;
      loadLibraryFaces();
    });
  });
  document.querySelectorAll("[data-music-play]").forEach((button) => {
    button.addEventListener("click", () => {
      const slot = button.closest("[data-music-slot]");
      if (slot) playLibraryMusic(button.getAttribute("data-music-play"), slot);
    });
  });
  if (!libState.summary && !libState.loading && !libState.error) loadLibraryFaces();
  else if (libState.error && !libState.summary) { /* the refusal stands until the member acts */ }
  else if (!libState.summary && !libState.loading) loadLibraryFaces();
}

/* ---------------- the Play upload / tray face ---------------- */

function renderPlayUploadCard() {
  const tray = trayState.items;
  const trayRows = tray === null
    ? `<p class="hint">Fetching the tray&hellip;</p>`
    : trayState.error
      ? roomErrorHtml(trayState.error)
      : tray.length === 0
        ? `<p class="hint">The tray is empty. A game file the Core cannot place: its shelf is unclear, or one already stands under its name: waits here with its reason.</p>`
        : `<div class="item-list">${tray.map((item) => `
            <div class="item">
              <div class="item-title"><span>${escapeHtml(item.filename)}</span><span class="badge warn">IN THE TRAY</span></div>
              <div class="item-meta">${escapeHtml(item.reason)}</div>
              <div class="item-actions">
                <label>Shelf <input type="text" data-tray-system="${escapeHtml(item.id)}" placeholder="Shelf name, e.g. gb" autocomplete="off" /></label>
                <button class="btn small" data-tray-shelve="${escapeHtml(item.id)}">Shelve it</button>
                <button class="btn small danger" data-tray-back="${escapeHtml(item.id)}">Take it back</button>
              </div>
            </div>`).join("")}</div>`;
  return `<section class="card" style="margin-top:16px" aria-label="Add a game">
    <h3>Add a game you own</h3>
    <p class="hint">Pick a game file and this desk uploads it to your Core, which shelves it under its system, or holds it in the tray below with the reason, in plain words.</p>
    <div class="form-row"><label for="play-upload-file">Choose a game file</label><input id="play-upload-file" type="file" /></div>
    <div class="form-row"><label for="play-upload-system">Shelf (optional: the Core can usually tell from the file's ending)</label>
    <input id="play-upload-system" type="text" placeholder="e.g. gb" autocomplete="off" /></div>
    <button class="btn primary" id="play-upload-go">Upload game</button>
    <div class="form-note ${escapeHtml(trayState.uploadTone)}" id="play-upload-note">${escapeHtml(trayState.uploadNote)}</div>
    <h3 style="margin-top:16px">The tray</h3>
    <div id="play-tray">${trayRows}</div>
    <div class="form-note ${escapeHtml(trayState.noteTone)}" id="play-tray-note">${escapeHtml(trayState.note)}</div>
  </section>`;
}

async function loadTray() {
  trayState.loading = true;
  try {
    const view = await dp0Faces().playTray();
    trayState.items = view.items;
    trayState.error = null;
  } catch (error) {
    trayState.error = playCleanError(error);
    trayState.items = null;
  }
  trayState.loading = false;
  if (currentPage() === "games") refreshPlay();
}

async function playUploadFromFace() {
  const input = document.getElementById("play-upload-file");
  const note = document.getElementById("play-upload-note");
  const file = input && input.files ? input.files[0] : null;
  if (!file) {
    trayState.uploadNote = "Choose a game file first.";
    trayState.uploadTone = "err";
    if (note) { note.className = "form-note err"; note.textContent = trayState.uploadNote; }
    return;
  }
  const system = (document.getElementById("play-upload-system")?.value || "").trim() || null;
  trayState.uploadNote = "Uploading…";
  trayState.uploadTone = "";
  if (note) { note.className = "form-note"; note.textContent = "Uploading…"; }
  try {
    const done = await dp0Faces().playUploadFile({
      name: file.name,
      size: file.size,
      system,
      readChunk: (offset, length) => readSliceBase64(file.slice(offset, offset + length)),
    });
    trayState.uploadNote = done.outcome.words;
    trayState.uploadTone = done.outcome.shelved ? "ok" : "";
    if (note) { note.className = `form-note ${trayState.uploadTone}`; note.textContent = trayState.uploadNote; }
    if (input) input.value = "";
    playState.systems = null;
    playState.shelves.clear();
    await loadTray();
    playLoadLibrary();
  } catch (error) {
    trayState.uploadNote = `Upload failed: ${playCleanError(error)}`;
    trayState.uploadTone = "err";
    if (note) { note.className = "form-note err"; note.textContent = trayState.uploadNote; }
  }
}

function bindPlayUpload() {
  document.getElementById("play-upload-go")?.addEventListener("click", playUploadFromFace);
  document.querySelectorAll("[data-tray-shelve]").forEach((button) => {
    button.addEventListener("click", async () => {
      const id = button.getAttribute("data-tray-shelve");
      const system = (document.querySelector(`[data-tray-system="${CSS.escape(id)}"]`)?.value || "").trim();
      const note = document.getElementById("play-tray-note");
      if (!system) {
        trayState.note = "Name the shelf first: the word the shelf goes by, like gb.";
        trayState.noteTone = "err";
        if (note) { note.className = "form-note err"; note.textContent = trayState.note; }
        return;
      }
      try {
        const outcome = await dp0Faces().playTrayShelve(id, system);
        trayState.note = outcome.words;
        trayState.noteTone = outcome.shelved ? "ok" : "";
        playState.systems = null;
        playState.shelves.clear();
        await loadTray();
        playLoadLibrary();
      } catch (error) {
        trayState.note = playCleanError(error);
        trayState.noteTone = "err";
        if (note) { note.className = "form-note err"; note.textContent = trayState.note; }
      }
    });
  });
  document.querySelectorAll("[data-tray-back]").forEach((button) => {
    button.addEventListener("click", async () => {
      const id = button.getAttribute("data-tray-back");
      try {
        await dp0Faces().playTrayTakeBack(id);
        trayState.note = "Taken back: it is gone from this node.";
        trayState.noteTone = "ok";
        await loadTray();
      } catch (error) {
        trayState.note = playCleanError(error);
        trayState.noteTone = "err";
        const note = document.getElementById("play-tray-note");
        if (note) { note.className = "form-note err"; note.textContent = trayState.note; }
      }
    });
  });
  if (trayState.items === null && !trayState.loading && !trayState.error) loadTray();
}


/* ---------------- ALL-APPS — space 30, the launcher drawer ----------------
 * Every app on this computer, in one place. The Rust bridge
 * (src/launcher.rs) enumerates the installed applications the
 * freedesktop way and opens the chosen one detached; this face
 * is search-first, in plain words, and works the same on every
 * desk — an ordinary feature, no capability gate. */

const allAppsState = { apps: null, loading: false, error: null, query: "", status: "" };

function renderAllApps() {
  const st = allAppsState;
  const shown = st.apps ? FacesLib.launcherSearch(st.apps, st.query) : [];
  const body = !st.apps
    ? `<p class="hint">Reading this computer's applications&hellip;</p>`
    : st.apps.length === 0
      ? `${emptyStateHtml("No applications were found on this computer.", "", "compact")}`
      : shown.length === 0
        ? `${emptyStateHtml("No app on this computer matches that search.", "", "compact")}`
        : `<div class="allapps-grid">${shown.map((app) => `
          <button class="allapp-tile" type="button" data-app-path="${escapeHtml(app.path)}" data-app-name="${escapeHtml(app.name)}" title="Open ${escapeHtml(app.name)}">
            ${app.icon
              ? `<img class="allapp-icon" src="${app.icon}" alt="" width="48" height="48" />`
              : `<span class="allapp-initial" aria-hidden="true">${escapeHtml(app.initial)}</span>`}
            <span class="allapp-name">${escapeHtml(app.name)}</span>
          </button>`).join("")}</div>`;
  return `
    <header class="module-head"><div><span class="eyebrow">MACKSIE / SPACE 30 · ALL APPS</span><h1 class="page-title">All Apps</h1><p class="page-sub">Every app on this computer, in one place. Search for an app, then choose it to open it: it opens on this computer, outside Macksie, and stays open when Macksie closes.</p></div><span class="badge neutral">${st.apps ? `${st.apps.length} APPS` : "READING"}</span></header>
    ${renderCoreBanner()}
    <label class="module-search"><span>SEARCH YOUR APPS</span><input id="allapps-search" type="search" autocomplete="off" placeholder="Type an app's name" value="${escapeHtml(st.query)}" /><small id="allapps-count">${st.apps ? `${shown.length} of ${st.apps.length} shown` : ""}</small></label>
    ${st.error ? (typeof roomErrorHtml === "function" ? roomErrorHtml(st.error) : `<div class="banner bad">${escapeHtml(st.error)}</div>`) : ""}
    ${st.status ? `<p class="hint">${escapeHtml(st.status)}</p>` : ""}
    ${body}
  `;
}

async function loadAllApps() {
  if (allAppsState.loading) return;
  allAppsState.loading = true;
  try {
    const viaShell = dp0Invoke("launcher_apps", {});
    if (viaShell) {
      allAppsState.apps = FacesLib.launcherAppsView(await viaShell).apps;
    } else {
      allAppsState.error = "The app drawer can only be read inside the desktop shell.";
      allAppsState.apps = [];
    }
  } catch (error) {
    allAppsState.error = `This computer's applications could not be read: ${playCleanError(error)}`;
    allAppsState.apps = [];
  }
  allAppsState.loading = false;
  if (currentPage() === "apps") {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderAllApps(); bindAllApps(); dp0AfterRender("apps"); }
  }
}

async function launchAllApp(path, name) {
  allAppsState.status = `Opening ${name}…`;
  try {
    const viaShell = dp0Invoke("launcher_launch", { path });
    if (!viaShell) throw new Error("Apps can only be opened inside the desktop shell.");
    FacesLib.launcherLaunchView(await viaShell);
    allAppsState.status = `${name} opened.`;
    toast("All Apps", `${name} opened.`, "");
  } catch (error) {
    allAppsState.status = `${name} did not open: ${playCleanError(error)}`;
  }
  if (currentPage() === "apps") {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderAllApps(); bindAllApps(); dp0AfterRender("apps"); }
  }
}

function bindAllApps() {
  const search = document.getElementById("allapps-search");
  search?.addEventListener("input", () => {
    allAppsState.query = search.value;
    const el = document.getElementById("page");
    if (el) {
      const wasFocused = document.activeElement === search;
      el.innerHTML = renderAllApps();
      bindAllApps();
      if (wasFocused) {
        const again = document.getElementById("allapps-search");
        if (again) { again.focus(); again.setSelectionRange(again.value.length, again.value.length); }
      }
      dp0AfterRender("apps");
    }
  });
  document.querySelectorAll(".allapp-tile").forEach((tile) => {
    tile.addEventListener("click", () => launchAllApp(tile.dataset.appPath, tile.dataset.appName));
  });
  if (!allAppsState.apps && !allAppsState.loading) loadAllApps();
  else if (search && !allAppsState.query) search.focus();
}

/* ---------------- the Sync face ---------------- */

function renderSyncFace() {
  const st = syncState.syncthing;
  const backup = syncState.backup;
  const peers = syncState.peers;
  const syncthingSection = !st
    ? `<p class="hint">Asking this machine's Syncthing how it stands&hellip;</p>`
    : !st.reachable
      ? `${emptyStateHtml(st.words, "", "compact")}`
      : `
      <p class="hint">This node: <span class="mono">${escapeHtml(st.myId || "—")}</span>${st.version ? ` · Syncthing ${escapeHtml(st.version)}` : ""}</p>
      <div class="item-list">${st.folders.map((folder) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(folder.label)}</span><span class="badge ${folder.state === "idle" ? "ok" : folder.state === "error" ? "bad" : "warn"}">${escapeHtml(folder.state.toUpperCase())}</span></div>
          <div class="item-meta">${folder.needFiles > 0 ? `${folder.needFiles} file${folder.needFiles === 1 ? "" : "s"} still to come (${formatBytes(folder.needBytes)})` : "Everything Syncthing knows about is here"}${folder.errors > 0 ? ` · ${folder.errors} error${folder.errors === 1 ? "" : "s"}` : ""}${folder.pullErrors > 0 ? ` · ${folder.pullErrors} pull error${folder.pullErrors === 1 ? "" : "s"}` : ""}</div>
        </div>`).join("")}</div>
      ${st.errors.length ? `<div class="banner bad">${st.errors.map(escapeHtml).join("<br/>")}</div>` : ""}
      <h3 style="margin-top:14px">Syncthing's other machines</h3>
      ${st.peers.length === 0
        ? `<p class="hint">Syncthing knows no other machines.</p>`
        : `<div class="item-list">${st.peers.map((peer) => `
          <div class="item"><div class="item-title"><span class="mono">${escapeHtml(short(peer.deviceId, 18))}</span><span class="badge ${peer.connected ? "ok" : "neutral"}">${peer.connected ? "CONNECTED" : "NOT CONNECTED"}</span></div>
          <div class="item-meta">${peer.connected ? escapeHtml(peer.address || "—") : "No live connection right now"}</div></div>`).join("")}</div>`}`;
  const backupSection = !backup
    ? `<p class="hint">Asking the Core for this member's backup standing&hellip;</p>`
    : `<p class="hint">${escapeHtml(backup.words)}</p>
       <dl class="kv">
         <dt>Held by</dt><dd>${backup.heldBy ? escapeHtml(backup.heldBy) : "no holder paired"}</dd>
         <dt>This member holds for</dt><dd>${backup.holdsFor ? escapeHtml(backup.holdsFor) : "nobody"}</dd>
         <dt>Last run</dt><dd>${backup.lastRun ? (backup.lastRun.complete ? `finished: ${backup.lastRun.files} files` : "did not finish") : "none recorded"}</dd>
       </dl>`;
  const meshSection = peers === null
    ? `<p class="hint">Asking the Core who else is on the mesh&hellip;</p>`
    : peers.length === 0
      ? emptyHintHtml(`No mesh peers are known to this Core right now.`)
      : `<div class="item-list">${peers.map((peer) => `
        <div class="item"><div class="item-title"><span class="mono">${escapeHtml(short(peer.deviceId, 18))}</span></div>
        <div class="item-meta">${escapeHtml(peer.address || "—")}</div></div>`).join("")}</div>`;
  return `
    <div class="item-actions"><a class="btn small" href="#/files">&larr; Back to your Files</a></div>
    <h1 class="page-title">Sync</h1>
    <p class="page-sub">How this machine's files stay in step: Syncthing moves the folders, the Core keeps the member backup, and the mesh names the other nodes. This face only reads: it changes nothing.</p>
    ${syncState.error ? roomErrorHtml(syncState.error) : ""}
    <h2 class="section-title">Syncthing on this machine</h2>
    ${syncthingSection}
    <div class="item-actions" style="margin-top:10px">
      <a class="btn" href="http://127.0.0.1:8384" target="_blank" rel="noopener">Open Syncthing</a>
      <button class="btn" id="sync-refresh">Ask again</button>
    </div>
    <h2 class="section-title">Member backup</h2>
    ${backupSection}
    <h2 class="section-title">Mesh peers</h2>
    ${meshSection}
  `;
}

async function loadSyncFace() {
  if (syncState.loading) return;
  syncState.loading = true;
  try {
    const viaShell = dp0Invoke("syncthing_status", {});
    if (viaShell) {
      syncState.syncthing = FacesLib.syncthingView(await viaShell);
    } else {
      syncState.syncthing = FacesLib.syncthingView({ reachable: false, message: "Syncthing's standing can only be read inside the desktop shell." });
    }
  } catch (error) {
    syncState.syncthing = FacesLib.syncthingView({ reachable: false, message: `Syncthing's standing could not be read: ${playCleanError(error)}` });
  }
  try {
    syncState.backup = await dp0Faces().backupStanding();
  } catch (error) {
    syncState.backup = FacesLib.backupView(null);
    syncState.error = playCleanError(error);
  }
  try {
    syncState.peers = FacesLib.meshPeersView(await apiGet("/mesh/peers"));
  } catch {
    syncState.peers = [];
  }
  syncState.loading = false;
  if (currentPage() === "sync") {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderSyncFace(); bindSyncFace(); dp0AfterRender("sync"); }
  }
}

function bindSyncFace() {
  document.getElementById("sync-refresh")?.addEventListener("click", () => {
    syncState.syncthing = null;
    syncState.backup = null;
    syncState.peers = null;
    syncState.error = null;
    const el = document.getElementById("page");
    if (el) el.innerHTML = renderSyncFace();
    bindSyncFace();
    loadSyncFace();
  });
  if (FacesLib.loadGate(syncState, !!syncState.syncthing, Date.now())) loadSyncFace();
}

/* ---------------- the Mail face ---------------- */

let mailState = {
  inbox: null,          // FacesLib.mailInboxView
  letter: null,         // FacesLib.mailLetterView, when one stands open
  folder: "INBOX",      // the folder the list stands in
  loading: false,
  failed: false,        // the last fetch was refused or unreachable
  error: null,
  note: "",
  noteTone: "",
  draftTo: "",
  draftSubject: "",
  draftBody: "",
};

/* Talk is one app: messages, mail and calls (founder 2026-12-18: "talk
 * and mail should be the same"). One tab strip on each of the three. */
function talkTabsHtml(active) {
  const tab = (key, href, label) => `<a class="talk-tab${active === key ? " on" : ""}" href="${href}"${active === key ? ' aria-current="page"' : ""}>${escapeHtml(tr(label))}</a>`;
  return `<nav class="talk-tabs" aria-label="Talk">${tab("talk", "#/talk", "Messages")}${tab("texts", "#/ward/texts", "Texts")}${tab("mail", "#/mail", "Mail")}${tab("calls", "#/ward/calls", "Calls")}${tab("tavern", "#/ward/tavern", "Tavern")}</nav>`;
}

function renderMailFace() {
  const inbox = mailState.inbox;
  const letter = mailState.letter;
  let body = "";
  if (letter) {
    body = `
      <h2 class="section-title">${escapeHtml(letter.subject || "(no subject)")}</h2>
      <p class="hint">From ${escapeHtml(letter.from)} · ${escapeHtml(FacesLib.mailDateWords(letter.dateUnix))}</p>
      ${letter.fromHtml ? `<p class="hint">This letter came dressed in finery; it is read here in plain words.</p>` : ""}
      <p style="white-space:pre-wrap">${escapeHtml(letter.text)}</p>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="mail-back">The letters</button>
        <button class="btn" id="mail-reply">Write back</button>
      </div>`;
  } else if (!inbox) {
    body = mailState.failed
      ? `<p class="hint fetch-fail">The letters could not be fetched.</p>`
      : `<p class="hint">The letters are being fetched&hellip;</p>`;
  } else if (!inbox.mailSet) {
    body = `${emptyStateHtml("No letters yet: the mail has not been tied to your name.", "", "compact")}`;
  } else {
    const inFolder = mailState.folder === "INBOX";
    const list = inbox.letters.length === 0
      ? emptyHintHtml(inFolder ? "Your box stands empty. No letters have landed yet." : "No letters you have sent stand here yet.")
      : `<div class="item-list">${inbox.letters.map((summary) => `
        <div class="item" data-mail-uid="${summary.uid}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(summary.subject || "(no subject)")}</span><span class="badge ${summary.seen ? "neutral" : "warn"}">${escapeHtml(summary.readWords)}</span></div>
          <div class="item-meta">${escapeHtml(summary.from)}</div>
          <div class="item-meta">${escapeHtml(FacesLib.mailDateWords(summary.dateUnix))}${summary.hasAttachment ? " · a parcel rides with it" : ""}</div>
        </div>`).join("")}</div>`;
    body = `
      ${inbox.address ? `<p class="hint">Your address: <span class="mono">${escapeHtml(inbox.address)}</span></p>` : ""}
      <div class="item-actions">
        <button class="btn" id="mail-folder-in">${inFolder ? "▸ " : ""}Letters in</button>
        <button class="btn" id="mail-folder-sent">${inFolder ? "" : "▸ "}Letters sent</button>
        <button class="btn" id="mail-refresh">Ask again</button>
      </div>
      <h2 class="section-title">${inFolder ? "Letters in" : "Letters sent"}</h2>
      ${list}
      <h2 class="section-title">Write a letter</h2>
      <div class="form-note ${escapeHtml(mailState.noteTone)}" id="mail-note">${escapeHtml(mailState.note)}</div>
      <label class="field"><span>To</span><input type="text" id="mail-to" value="${escapeHtml(mailState.draftTo)}" /></label>
      <label class="field"><span>Subject</span><input type="text" id="mail-subject" value="${escapeHtml(mailState.draftSubject)}" /></label>
      <label class="field"><span>The letter</span><textarea id="mail-body" rows="6">${escapeHtml(mailState.draftBody)}</textarea></label>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="mail-send">Send the letter</button>
      </div>`;
  }
  return `${talkTabsHtml("mail")}
    <h1 class="page-title">Mail</h1>
    <p class="page-sub">Your letters, read and written through your home Core. The letters live on the Macksie mail server (mail.macksie.com), not on this computer, and any mail app can read them too, over IMAP. This face is one road to them, not the only one.</p>
    <p class="hint">${escapeHtml(FacesLib.MAIL_INTRO)}</p>
    ${mailState.error ? roomErrorHtml(mailState.error) : ""}
    ${body}
  `;
}

async function loadMailFace() {
  if (mailState.loading) return;
  mailState.loading = true;
  try {
    mailState.inbox = await dp0Faces().mailInbox(mailState.folder);
    mailState.failed = false;
    mailState.error = null;
  } catch (error) {
    mailState.failed = true;
    mailState.error = playCleanError(error);
  }
  mailState.loading = false;
  if (currentPage() === "mail") {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderMailFace(); bindMailFace(); dp0AfterRender("mail"); }
  }
}

/* ------------------------------------------------------------------ *
 *  Tally — the polling app, attached to the Plaza (not a grid space).
 *  "Ask a question, let people vote, watch the count together."
 *  The heart (request bodies, deadline words, result rows) lives in
 *  tally.js; this paints it. Counts are counts: the lists below are
 *  ordered by time alone, never by votes or comments.
 * ------------------------------------------------------------------ */

const tallyState = {
  home: null, poll: null, thread: null, failed: false, error: null, loading: false,
  mode: "bars", view: "home", note: "", noteTone: "", picked: null, timer: null,
};

const tallyCall = (method, path, body) => {
  if (!dp0.session || !dp0.session.member()) return Promise.reject(new Error(SIGNED_OUT_SENTENCE));
  return dp0.session.authedRequest(method, path, body);
};

function tallyNow() { return Math.floor(Date.now() / 1000); }

function tallyPollCard(poll) {
  const T = window.TallyLib;
  const flag = poll.final ? `<span class="badge tally-final">FINAL</span>` : poll.daily ? `<span class="badge tally-daily">Daily Question</span>` : "";
  return `<a class="item tally-card" href="#/tally/${escapeHtml(poll.poll_id)}">
    <div class="item-title"><span>${escapeHtml(poll.question)}</span>${flag}</div>
    <div class="item-meta">${escapeHtml(T.kindWords(poll))} · asked by ${escapeHtml(poll.asker)}</div>
    <div class="item-meta">${escapeHtml(T.deadlineWords(poll, tallyNow()))}</div>
  </a>`;
}

function tallyList(title, polls, empty) {
  return `<h2 class="section-title">${escapeHtml(title)}</h2>${polls && polls.length
    ? `<div class="item-list">${polls.map(tallyPollCard).join("")}</div>` : emptyHintHtml(empty)}`;
}

function tallyResultsHtml(poll) {
  const T = window.TallyLib;
  if (!poll.results_visible) return `<p class="hint tally-hidden">The count is hidden until you vote, no bandwagoning.</p>`;
  const rows = T.resultRows(poll);
  const modes = T.TALLY_RESULT_MODES.map((m) => `<button class="btn tally-mode${tallyState.mode === m.id ? " on" : ""}" data-tally-mode="${m.id}" aria-pressed="${tallyState.mode === m.id}">${m.name}</button>`).join("");
  const body = rows.map((r) => {
    const figure = tallyState.mode === "percent" ? `${r.percent}%` : String(r.votes);
    return `<div class="tally-row"><div class="tally-row-label"><span>${escapeHtml(r.label)}</span><strong class="tally-figure" data-count="${tallyState.mode === "percent" ? r.percent : r.votes}" data-suffix="${tallyState.mode === "percent" ? "%" : ""}">${figure}</strong></div>${tallyState.mode === "numbers" ? "" : `<div class="tally-bar" aria-hidden="true"><span style="width:${r.width}%"></span></div>`}${r.note ? `<div class="item-meta">${escapeHtml(r.note)}</div>` : ""}</div>`;
  }).join("");
  const names = poll.voters ? `<h3 class="section-title">Who voted</h3><ul class="tally-voters">${poll.voters.map((v) => `<li>${escapeHtml(v.member)}</li>`).join("")}</ul>` : "";
  return `<div class="item-actions tally-modes">${modes}</div><div class="tally-results">${body}</div><p class="hint">${escapeHtml(T.summaryWords(poll))}</p>${names}`;
}

function tallyBallotHtml(poll) {
  if (poll.final) return `<p class="hint">This poll is closed. Its count is FINAL.</p>`;
  if (poll.my_vote && !poll.allow_change) return `<p class="hint">You voted. The asker has locked votes.</p>`;
  const choices = poll.choices || [];
  const photo = (c) => c.photo ? `<img class="tally-photo" src="${escapeHtml(c.photo)}" alt="${escapeHtml(c.label)}" />` : "";
  const mine = poll.my_vote ? poll.my_vote.value : null;
  let inner = "";
  if (poll.kind === "pick_one") {
    inner = choices.map((c) => `<button class="btn tally-big${mine && mine[0] === c.choice_id ? " on" : ""}" data-tally-pick="${escapeHtml(c.choice_id)}">${photo(c)}${escapeHtml(c.label)}</button>`).join("");
  } else if (poll.kind === "pick_many") {
    const chosen = tallyState.picked || mine || [];
    inner = choices.map((c) => `<label class="tally-tick"><input type="checkbox" data-tally-many="${escapeHtml(c.choice_id)}"${chosen.includes(c.choice_id) ? " checked" : ""}/> ${photo(c)}${escapeHtml(c.label)}</label>`).join("")
      + `<button class="btn tally-big" id="tally-send-many">Send my picks</button>`;
  } else if (poll.kind === "ranked") {
    const order = tallyState.picked || mine || choices.map((c) => c.choice_id);
    const byId = new Map(choices.map((c) => [c.choice_id, c]));
    inner = `<ol class="tally-rank">${order.filter((id) => byId.has(id)).map((id, i) => `<li>${photo(byId.get(id))}${escapeHtml(byId.get(id).label)} <button class="btn" data-tally-up="${i}" aria-label="Move up">▲</button> <button class="btn" data-tally-down="${i}" aria-label="Move down">▼</button></li>`).join("")}</ol><button class="btn tally-big" id="tally-send-rank">Send my order</button>`;
  } else if (poll.kind === "rate") {
    inner = [1, 2, 3, 4, 5].map((n) => `<button class="btn tally-big${mine === n ? " on" : ""}" data-tally-rate="${n}" aria-label="${n} of 5">${n} ★</button>`).join("");
  } else if (poll.kind === "scale") {
    inner = `<input type="range" aria-label="Slide between 0 and 100" min="0" max="100" value="${mine == null ? 50 : mine}" id="tally-scale" /><output id="tally-scale-out">${mine == null ? 50 : mine}</output><button class="btn tally-big" id="tally-send-scale">Send</button>`;
  }
  const suggest = ["pick_one", "pick_many", "ranked"].includes(poll.kind) && !poll.yes_no
    ? `<details class="tally-suggest"><summary>Suggest another choice</summary><label class="field"><span>Your choice</span><input type="text" id="tally-suggest-label" maxlength="120" /></label><button class="btn" id="tally-suggest-send">Suggest it: the asker decides</button></details>` : "";
  const waiting = (poll.waiting_suggestions || []).map((w) => poll.asker === (dp0.session && dp0.session.member && dp0.session.member())
    ? `<div class="item"><span>${escapeHtml(w.label)} <span class="hint">suggested by ${escapeHtml(w.suggested_by || "")}</span></span> <button class="btn" data-tally-approve="${escapeHtml(w.choice_id)}">Add it</button> <button class="btn" data-tally-decline="${escapeHtml(w.choice_id)}">Not this one</button></div>`
    : `<div class="item hint">Your suggestion “${escapeHtml(w.label)}” is waiting for the asker.</div>`).join("");
  return `<div class="tally-ballot">${inner}</div>${suggest}${waiting}`;
}

function renderTallyFace() {
  const T = window.TallyLib;
  const head = `<h1 class="page-title">Tally</h1><p class="page-sub tally-sentence">${escapeHtml(T.TALLY_SENTENCE)}</p>`;
  const note = tallyState.note ? `<div class="form-note ${escapeHtml(tallyState.noteTone)}" role="status">${escapeHtml(tallyState.note)}</div>` : "";
  const routeId = currentPage().startsWith("tally/") ? currentPage().slice(6) : "";
  tallyState.view = routeId === "ask" ? "ask" : routeId ? "poll" : "home";
  if (tallyState.view === "poll" && tallyState.poll && tallyState.poll.poll_id !== routeId) tallyState.poll = null;
  if (tallyState.error) return `${head}${roomErrorHtml(tallyState.error)}`;
  if (tallyState.view === "ask") {
    const kinds = T.TALLY_KINDS.map((k) => `<option value="${k.id}">${escapeHtml(k.name)}: ${escapeHtml(k.hint)}</option>`).join("");
    const closes = T.TALLY_CLOSES.map((c) => `<option value="${c.id}"${c.id === "day" ? " selected" : ""}>${c.name}</option>`).join("");
    const attach = T.TALLY_ATTACH.map((a) => `<option value="${a.id}">${a.name}</option>`).join("");
    const boxes = [1, 2, 3, 4, 5, 6].map((n) => `<label class="field"><span>Choice ${n}</span><input type="text" class="tally-choice" maxlength="120" /></label>`).join("");
    return `${head}${note}<h2 class="section-title">Ask a question</h2>
      <label class="field"><span>Your question</span><input type="text" id="tally-q" maxlength="500" /></label>
      <label class="field"><span>What kind of poll</span><select id="tally-kind">${kinds}</select></label>
      <div id="tally-choices">${boxes}</div>
      <label class="field"><span>Closes</span><select id="tally-closes">${closes}</select></label>
      <label class="field"><span>Where does it go</span><select id="tally-attach">${attach}</select></label>
      <label class="field" id="tally-target-wrap" hidden><span>Its id (the post, topic or room)</span><input type="text" id="tally-target" /></label>
      <label class="tally-tick"><input type="checkbox" id="tally-named" /> Named votes (shown on each voter's Wall). Off means quiet: counts only.</label>
      <label class="tally-tick"><input type="checkbox" id="tally-hide" /> Hide results until a person has voted</label>
      <label class="tally-tick"><input type="checkbox" id="tally-lock" /> Lock votes once cast</label>
      <div class="item-actions"><button class="btn tally-big" id="tally-ask-send">Ask it</button> <button class="btn" id="tally-cancel">Back to Tally</button></div>`;
  }
  if (tallyState.view === "poll") {
    const poll = tallyState.poll;
    if (!poll) return `${head}<p class="hint">The poll is being fetched&hellip;</p>`;
    const me = dp0.session && dp0.session.member && dp0.session.member();
    const owner = me && poll.asker === me ? `<div class="item-actions">${poll.final ? `<button class="btn" id="tally-pin">${poll.pinned ? "Unpin from my Wall" : "Pin this result to my Wall"}</button>` : `<button class="btn" id="tally-close">Close it now</button>`}</div>` : "";
    const thread = (tallyState.thread || []).map((c) => `<div class="item"><div class="item-title">${escapeHtml(c.author_identity)}</div><p>${escapeHtml(c.body)}</p></div>`).join("");
    return `${head}${note}<p><a href="#/tally">← Tally</a></p>
      <h2 class="section-title tally-q">${escapeHtml(poll.question)} ${poll.final ? `<span class="badge tally-final">FINAL</span>` : ""}</h2>
      <p class="hint">${escapeHtml(T.kindWords(poll))} · asked by ${escapeHtml(poll.asker)} · ${escapeHtml(T.deadlineWords(poll, tallyNow()))}</p>
      <p class="hint">${escapeHtml(T.votingWords(poll))}</p>
      ${tallyBallotHtml(poll)}
      <h2 class="section-title">The count</h2>${tallyResultsHtml(poll)}${owner}
      <h2 class="section-title">Talk it over</h2>${thread || emptyHintHtml("No one has said anything yet.")}
      <label class="field" for="tally-say"><span>Add to the talk</span><textarea id="tally-say" rows="2"></textarea></label><button class="btn" id="tally-say-send">Say it</button>`;
  }
  const h = tallyState.home;
  if (!h) return `${head}<p class="hint">${tallyState.failed ? "Tally could not be reached." : "Tally is being fetched&hellip;"}</p>`;
  const daily = h.daily ? `<h2 class="section-title">The Daily Question</h2><div class="item-list">${tallyPollCard(h.daily)}</div>` : `<h2 class="section-title">The Daily Question</h2>${emptyHintHtml("No Daily Question yet today. A knight or dame posts one each day.")}`;
  return `${head}${note}<div class="item-actions"><button class="btn tally-big" id="tally-ask">Ask a question</button></div>
    <p class="hint">${escapeHtml(T.TALLY_ORDER_WORDS)}</p>${daily}
    ${tallyList("Closing soon", h.closing_soon, "Nothing is closing soon.")}
    ${tallyList("Polls you made", h.mine, "You have not asked anything yet.")}
    ${tallyList("Polls you voted in", h.voted, "You have not voted yet.")}
    ${tallyList("Newest", h.newest, "No polls yet. Be the first to ask.")}`;
}

function tallyPaint() {
  if (!currentPage().startsWith("tally")) return;
  const el = document.getElementById("page");
  if (!el) return;
  el.innerHTML = renderTallyFace();
  bindTallyFace();
  tallyCountUp();
  dp0AfterRender("tally");
}

/* The count climbs to its number as votes land. Reduced motion: it just stands there. */
function tallyCountUp() {
  const reduce = typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  document.querySelectorAll(".tally-figure[data-count]").forEach((el) => {
    const to = Number(el.getAttribute("data-count")) || 0;
    const suffix = el.getAttribute("data-suffix") || "";
    if (reduce || to === 0) { el.textContent = `${to}${suffix}`; return; }
    const start = performance.now();
    const step = (t) => {
      const k = Math.min(1, (t - start) / 450);
      el.textContent = `${Math.round(to * k)}${suffix}`;
      if (k < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  });
}

async function loadTallyFace() {
  if (tallyState.loading) return;
  tallyState.loading = true;
  try {
    const route = currentPage();
    const id = route.startsWith("tally/") ? route.slice(6) : "";
    if (id === "ask") { tallyState.loading = false; return; }
    else if (id) {
      tallyState.view = "poll";
      tallyState.poll = await tallyCall("GET", `/api/v1/tally/polls/${encodeURIComponent(id)}`, null);
      tallyState.thread = await tallyCall("GET", `/api/v1/tally/polls/${encodeURIComponent(id)}/comments`, null).catch(() => []);
    } else {
      tallyState.view = "home";
      tallyState.home = await tallyCall("GET", "/api/v1/tally/home", null);
    }
    tallyState.failed = false;
    tallyState.error = null;
  } catch (error) {
    tallyState.failed = true;
    tallyState.error = playCleanError(error);
  }
  tallyState.loading = false;
  // A refresh pass never wipes what the member is in the middle of typing.
  const typing = document.activeElement && /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName) && document.activeElement.closest("#page");
  const typed = [...document.querySelectorAll("#tally-say, #tally-suggest-label")].some((i) => i.value);
  if (typing || typed) return;
  tallyPaint();
}

async function tallyAct(method, path, body, done) {
  try {
    const answer = await tallyCall(method, path, body);
    tallyState.note = done || "";
    tallyState.noteTone = "ok";
    return answer;
  } catch (error) {
    tallyState.note = playCleanError(error);
    tallyState.noteTone = "warn";
    return null;
  }
}

function bindTallyFace() {
  const T = window.TallyLib;
  const $ = (id) => document.getElementById(id);
  const poll = tallyState.poll;
  const base = poll ? `/api/v1/tally/polls/${encodeURIComponent(poll.poll_id)}` : "";
  const vote = async (picked) => {
    const answer = await tallyAct("POST", `${base}/vote`, T.answerBody(poll, picked), "Your vote is in.");
    if (answer) { tallyState.poll = answer; tallyState.picked = null; }
    tallyPaint();
  };
  $("tally-ask")?.addEventListener("click", () => { window.location.hash = "#/tally/ask"; });
  $("tally-cancel")?.addEventListener("click", () => { window.location.hash = "#/tally"; });
  $("tally-attach")?.addEventListener("change", (e) => { $("tally-target-wrap").hidden = !e.target.value; });
  $("tally-kind")?.addEventListener("change", (e) => { $("tally-choices").hidden = ["yes_no", "rate", "scale"].includes(e.target.value); });
  $("tally-ask-send")?.addEventListener("click", async () => {
    const built = T.pollCreateBody({
      question: $("tally-q").value, kind: $("tally-kind").value, closes_in: $("tally-closes").value,
      choices: [...document.querySelectorAll(".tally-choice")].map((i) => i.value),
      named: $("tally-named").checked, hide_until_voted: $("tally-hide").checked, lock_votes: $("tally-lock").checked,
      attach_surface: $("tally-attach").value, attach_target: $("tally-target").value,
    });
    if (built.error) { tallyState.note = built.error; tallyState.noteTone = "warn"; tallyPaint(); return; }
    const made = await tallyAct("POST", "/api/v1/tally/polls", built.body, "Your poll is up.");
    if (made) { window.location.hash = `#/tally/${made.poll_id}`; } else { tallyPaint(); }
  });
  document.querySelectorAll("[data-tally-mode]").forEach((b) => b.addEventListener("click", () => { tallyState.mode = b.getAttribute("data-tally-mode"); tallyPaint(); }));
  if (!poll) return;
  document.querySelectorAll("[data-tally-pick]").forEach((b) => b.addEventListener("click", () => vote([b.getAttribute("data-tally-pick")])));
  document.querySelectorAll("[data-tally-rate]").forEach((b) => b.addEventListener("click", () => vote(Number(b.getAttribute("data-tally-rate")))));
  $("tally-scale")?.addEventListener("input", (e) => { $("tally-scale-out").textContent = e.target.value; });
  $("tally-send-scale")?.addEventListener("click", () => vote(Number($("tally-scale").value)));
  $("tally-send-many")?.addEventListener("click", () => vote([...document.querySelectorAll("[data-tally-many]:checked")].map((i) => i.getAttribute("data-tally-many"))));
  const move = (i, d) => {
    const order = [...(tallyState.picked || (poll.my_vote && poll.my_vote.value) || poll.choices.map((c) => c.choice_id))];
    const j = i + d;
    if (j < 0 || j >= order.length) return;
    [order[i], order[j]] = [order[j], order[i]];
    tallyState.picked = order;
    tallyPaint();
  };
  document.querySelectorAll("[data-tally-up]").forEach((b) => b.addEventListener("click", () => move(Number(b.getAttribute("data-tally-up")), -1)));
  document.querySelectorAll("[data-tally-down]").forEach((b) => b.addEventListener("click", () => move(Number(b.getAttribute("data-tally-down")), 1)));
  $("tally-send-rank")?.addEventListener("click", () => vote(tallyState.picked || (poll.my_vote && poll.my_vote.value) || poll.choices.map((c) => c.choice_id)));
  $("tally-suggest-send")?.addEventListener("click", async () => {
    const answer = await tallyAct("POST", `${base}/suggest`, { label: $("tally-suggest-label").value }, "Suggested. The asker decides.");
    if (answer) tallyState.poll = answer;
    tallyPaint();
  });
  const decide = (attr, approve) => document.querySelectorAll(`[${attr}]`).forEach((b) => b.addEventListener("click", async () => {
    const answer = await tallyAct("POST", `${base}/suggestions/${encodeURIComponent(b.getAttribute(attr))}`, { approve }, approve ? "Added." : "Left out.");
    if (answer) tallyState.poll = answer;
    tallyPaint();
  }));
  decide("data-tally-approve", true);
  decide("data-tally-decline", false);
  $("tally-close")?.addEventListener("click", async () => { const a = await tallyAct("POST", `${base}/close`, {}, "Closed. The count is FINAL."); if (a) tallyState.poll = a; tallyPaint(); });
  $("tally-pin")?.addEventListener("click", async () => { const a = await tallyAct("POST", `${base}/pin`, { pinned: !poll.pinned }, poll.pinned ? "Unpinned." : "Pinned to your Wall."); if (a) tallyState.poll = a; tallyPaint(); });
  $("tally-say-send")?.addEventListener("click", async () => {
    const said = await tallyAct("POST", `${base}/comments`, { body: $("tally-say").value }, "Said.");
    if (said) tallyState.thread = [...(tallyState.thread || []), said];
    tallyPaint();
  });
}

/* ------------------------------------------------------------------
 *  Proof — the fact-checking app, attached to the Plaza (not a grid space).
 *  "People bring claims here. Together we find the proof and stamp the answer."
 *  The heart (request bodies, count words) lives in proof.js; this
 *  paints it. No source, no stamp. Every list is time order — evidence
 *  newest-first, and a "solid" mark never moves a piece.
 * ------------------------------------------------------------------ */

const proofState = {
  home: null, claim: null, thread: null, book: null, failed: false, error: null, loading: false,
  view: "home", note: "", noteTone: "", query: "",
};

const proofCall = (method, path, body) => {
  if (!dp0.session || !dp0.session.member()) return Promise.reject(new Error(SIGNED_OUT_SENTENCE));
  return dp0.session.authedRequest(method, path, body);
};

function proofRoute() {
  const rest = currentPage().startsWith("proof/") ? currentPage().slice(6) : "";
  if (rest === "ask" || rest.startsWith("ask/")) return { view: "ask", post: rest.slice(4) };
  if (rest === "book") return { view: "book" };
  return rest ? { view: "claim", id: rest } : { view: "home" };
}

function proofCard(claim) {
  const P = window.ProofLib;
  const tag = claim.stamp
    ? `<span class="badge proof-stamp proof-${escapeHtml(claim.stamp.verdict.toLowerCase())}">${escapeHtml(claim.stamp.verdict)}</span>`
    : `<span class="badge proof-gathering">${escapeHtml(P.verdictTag(claim))}</span>`;
  return `<a class="item proof-card" href="#/proof/${escapeHtml(claim.claim_id)}">
    <div class="item-title">${tag} ${escapeHtml(claim.text)}</div>
    <div class="item-meta">${escapeHtml(P.statusWords(claim))} · ${claim.evidence_count === 1 ? "1 piece of evidence" : `${claim.evidence_count} pieces of evidence`} · ${escapeHtml(P.peopleWords(claim.people))}</div>
  </a>`;
}

function proofList(title, claims, empty) {
  return `<h2 class="section-title">${escapeHtml(title)}</h2>${claims && claims.length
    ? `<div class="item-list">${claims.map(proofCard).join("")}</div>` : emptyHintHtml(empty)}`;
}

function proofCountHtml(claim) {
  const P = window.ProofLib;
  const rows = P.peopleRows(claim.people).map((r) => `<div class="tally-row"><div class="tally-row-label"><span>${escapeHtml(r.label)}</span><strong class="tally-figure" data-count="${r.votes}">${r.votes}</strong></div><div class="tally-bar" aria-hidden="true"><span style="width:${r.width}%"></span></div></div>`).join("");
  return `<div class="proof-count" aria-live="polite">${rows}<p class="hint">${escapeHtml(P.peopleWords(claim.people))}</p></div>`;
}

function proofStampHtml(claim) {
  const P = window.ProofLib;
  const s = claim.stamp;
  if (!s) return `<div class="proof-stampbox proof-none"><span class="proof-stamp-word">NO STAMP YET</span><p class="hint">${escapeHtml(P.statusWords(claim))}. A knight or dame stamps once the evidence is strong, and never without a source.</p></div>`;
  const keys = (s.key_evidence || []).map((id) => (claim.evidence || []).find((e) => e.evidence_id === id)).filter(Boolean)
    .map((e) => `<li>${e.url ? `<a href="${escapeHtml(e.url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(e.kind_label)}</a>` : escapeHtml(e.kind_label)}: ${escapeHtml(e.note || e.url || "")}</li>`).join("");
  return `<div class="proof-stampbox proof-${escapeHtml(s.verdict.toLowerCase())}">
    <span class="proof-stamp-word">${escapeHtml(s.verdict)}</span>
    <p>${escapeHtml(P.stampWords(s))}</p>
    ${s.note ? `<p>${escapeHtml(s.note)}</p>` : ""}
    <p class="hint">The people's count when it was stamped: ${escapeHtml(P.peopleWords(s.people_at_stamp))}</p>
    ${P.disagrees(s, claim.people) ? `<p class="hint">The stamp and the people's count do not agree. Both stay in plain sight.</p>` : ""}
    ${keys ? `<h3 class="section-title">Key evidence</h3><ul>${keys}</ul>` : ""}
  </div>`;
}

function proofEvidenceHtml(claim) {
  const items = (claim.evidence || []).map((e) => `<div class="item proof-evidence">
    <div class="item-title"><span class="badge proof-kind">${escapeHtml(e.kind_label)}</span> ${e.url ? `<a href="${escapeHtml(e.url)}" target="_blank" rel="noopener noreferrer">${escapeHtml(e.url)}</a>` : ""}</div>
    ${e.note ? `<p>${escapeHtml(e.note)}</p>` : ""}
    <div class="item-meta">brought by ${escapeHtml(e.member)} · ${escapeHtml(window.ProofLib.printedDate(e.added_at_unix))} · <span class="proof-solid-count">${e.solid_count} marked solid</span></div>
    <button class="btn proof-solid${e.solid_by_me ? " on" : ""}" data-proof-solid="${escapeHtml(e.evidence_id)}" data-on="${e.solid_by_me ? "1" : "0"}" aria-pressed="${e.solid_by_me ? "true" : "false"}">${e.solid_by_me ? "Solid: taken back" : "Mark solid"}</button>
  </div>`).join("");
  return items ? `<div class="item-list">${items}</div>` : emptyHintHtml("No evidence yet. Bring the first piece: voting opens when you do.");
}

function proofEvidenceForm(prefix, button) {
  const P = window.ProofLib;
  const kinds = P.PROOF_KINDS.map((k) => `<option value="${k.id}">${escapeHtml(k.name)}: ${escapeHtml(k.hint)}</option>`).join("");
  return `<label class="field"><span>What kind of evidence</span><select id="${prefix}-kind">${kinds}</select></label>
    <label class="field"><span>A link (http:// or https://)</span><input type="url" id="${prefix}-url" maxlength="500" /></label>
    <label class="field"><span>A few words about it</span><textarea id="${prefix}-note" rows="2" maxlength="1000"></textarea></label>
    <button class="btn tally-big" id="${prefix}-send">${escapeHtml(button)}</button>`;
}

function renderProofFace() {
  const P = window.ProofLib;
  const head = `<h1 class="page-title">Proof</h1><p class="page-sub tally-sentence proof-sentence">${escapeHtml(P.PROOF_SENTENCE)}</p>`;
  const note = proofState.note ? `<div class="form-note ${escapeHtml(proofState.noteTone)}" role="status">${escapeHtml(proofState.note)}</div>` : "";
  const route = proofRoute();
  proofState.view = route.view;
  if (route.view === "claim" && proofState.claim && proofState.claim.claim_id !== route.id) proofState.claim = null;
  if (proofState.error) return `${head}${roomErrorHtml(proofState.error)}`;
  if (route.view === "ask") {
    return `${head}${note}<p><a href="#/proof">← Proof</a></p><h2 class="section-title">Bring a claim</h2>
      <label class="field"><span>Is it true that…?</span><input type="text" id="proof-text" maxlength="500" /></label>
      <label class="field"><span>Paste the post, the headline, or say where you saw it</span><textarea id="proof-context" rows="4" maxlength="2000"></textarea></label>
      <label class="field"><span>Carrying a Plaza post? Its id (optional)</span><input type="text" id="proof-post" value="${escapeHtml(route.post || "")}" /></label>
      <p class="hint">${escapeHtml(P.PROOF_CENTRE_WORDS)}</p>
      <div class="item-actions"><button class="btn tally-big" id="proof-ask-send">Ask it</button> <button class="btn" id="proof-cancel">Back to Proof</button></div>`;
  }
  if (route.view === "book") {
    const b = proofState.book;
    const found = b ? proofList("Settled claims", b.claims, "Nothing has been stamped yet.") : `<p class="hint">${proofState.failed ? "The Book could not be reached." : "The Book of Proof is being fetched&hellip;"}</p>`;
    return `${head}${note}<p><a href="#/proof">← Proof</a></p><h2 class="section-title">The Book of Proof</h2>
      <p class="hint">Every settled claim, kept forever, with every stamp it ever wore.</p>
      <label class="field" for="proof-q"><span>Search the Book</span><input type="search" id="proof-q" value="${escapeHtml(proofState.query)}" /></label>
      <button class="btn" id="proof-q-go">Search</button>${found}`;
  }
  if (route.view === "claim") {
    const c = proofState.claim;
    if (!c) return `${head}<p class="hint">${proofState.failed ? "That claim could not be reached." : "The claim is being fetched&hellip;"}</p>`;
    const thread = (proofState.thread || []).map((m) => `<div class="item"><div class="item-title">${escapeHtml(m.author_identity)}</div><p>${escapeHtml(m.body)}</p></div>`).join("");
    const history = (c.history || []).length > 1 || (c.history || []).some((s) => s.reopened_at_unix)
      ? `<h2 class="section-title">Every stamp it ever wore</h2><ul class="proof-history">${c.history.map((s) => `<li>${escapeHtml(P.historyWords(s))}</li>`).join("")}</ul>` : "";
    const ballot = c.vote_unlocked
      ? `<div class="tally-ballot">${P.PROOF_VOTES.map((v) => `<button class="btn tally-big${c.poll && c.poll.my_vote && c.poll.my_vote.value && c.poll.choices.find((x) => x.label === v.name && x.choice_id === c.poll.my_vote.value[0]) ? " on" : ""}" data-proof-vote="${v.id}">${v.name}</button>`).join("")}</div><p class="hint">${escapeHtml(c.vote_note)}</p>`
      : `<p class="hint proof-locked">${escapeHtml(c.vote_note)}</p>`;
    const stampForm = c.status === "settled" ? "" : `<details class="tally-suggest"><summary>Stamp it (knights and dames)</summary>
      <label class="field"><span>The verdict</span><select id="proof-verdict">${P.PROOF_VERDICTS.map((v) => `<option>${v}</option>`).join("")}</select></label>
      ${(c.evidence || []).map((e) => `<label class="tally-tick"><input type="checkbox" data-proof-key="${escapeHtml(e.evidence_id)}" /> ${escapeHtml(e.kind_label)}: ${escapeHtml((e.note || e.url || "").slice(0, 80))}</label>`).join("") || emptyHintHtml("No source, no stamp. Bring evidence first.")}
      <label class="field"><span>A line under the stamp (optional)</span><input type="text" id="proof-stamp-note" maxlength="500" /></label>
      <button class="btn tally-big" id="proof-stamp-send">Stamp it</button></details>`;
    const reopenForm = c.status === "settled" ? `<details class="tally-suggest"><summary>Reopen it with new evidence</summary><p class="hint">The old stamp stays in the history, dated.</p>${proofEvidenceForm("proof-reopen", "Reopen the claim")}</details>` : "";
    return `${head}${note}<p><a href="#/proof">← Proof</a> · <a href="#/proof/book">The Book of Proof</a></p>
      <h2 class="section-title proof-claim">${escapeHtml(c.text)}</h2>
      ${c.context ? `<blockquote class="proof-context">${escapeHtml(c.context)}</blockquote>` : ""}
      <p class="hint">Asked by ${escapeHtml(c.asker)} · ${escapeHtml(P.printedDate(c.created_at_unix))}${c.from_plaza ? " · carried from the Plaza" : ""}</p>
      <div class="proof-stage"><div class="proof-stage-stamp"><h2 class="section-title">The stamp</h2>${proofStampHtml(c)}</div>
      <div class="proof-stage-count"><h2 class="section-title">The people's count</h2>${proofCountHtml(c)}${ballot}</div></div>
      ${stampForm}${reopenForm}${history}
      <h2 class="section-title">The evidence</h2><p class="hint">Newest first. A solid mark never moves a piece.</p>${proofEvidenceHtml(c)}
      <details class="tally-suggest"><summary>Bring evidence</summary>${proofEvidenceForm("proof-ev", "Add the evidence")}</details>
      <h2 class="section-title">Talk it over</h2><p class="hint">The long argument lives here, not in the evidence.</p>${thread || emptyHintHtml("No one has said anything yet.")}
      <label class="field" for="proof-say"><span>Add to the talk</span><textarea id="proof-say" rows="2"></textarea></label><button class="btn" id="proof-say-send">Say it</button>
      <p class="hint">${escapeHtml(P.PROOF_CENTRE_WORDS)}</p>`;
  }
  const h = proofState.home;
  if (!h) return `${head}<p class="hint">${proofState.failed ? "Proof could not be reached." : "Proof is being fetched&hellip;"}</p>`;
  return `${head}${note}<div class="item-actions"><button class="btn tally-big" id="proof-ask">Bring a claim</button> <a class="btn" href="#/proof/book">The Book of Proof</a></div>
    <p class="hint">${escapeHtml(P.PROOF_ORDER_WORDS)}</p>
    ${proofList("Newest claims", h.newest, "No claims yet. Be the first to bring one.")}
    ${proofList("Gathering now", h.gathering_now, "Nothing is gathering right now.")}
    ${proofList("Recently settled", h.recently_settled, "Nothing has been stamped yet.")}`;
}

function proofPaint() {
  if (!currentPage().startsWith("proof")) return;
  const el = document.getElementById("page");
  if (!el) return;
  el.innerHTML = renderProofFace();
  bindProofFace();
  tallyCountUp();
  dp0AfterRender("proof");
}

async function loadProofFace() {
  if (proofState.loading) return;
  proofState.loading = true;
  try {
    const route = proofRoute();
    if (route.view === "ask") { proofState.loading = false; return; }
    if (route.view === "book") {
      proofState.book = await proofCall("GET", `/api/v1/proof/book${proofState.query ? `?q=${encodeURIComponent(proofState.query)}` : ""}`, null);
    } else if (route.view === "claim") {
      proofState.claim = await proofCall("GET", `/api/v1/proof/claims/${encodeURIComponent(route.id)}`, null);
      proofState.thread = await proofCall("GET", `/api/v1/proof/claims/${encodeURIComponent(route.id)}/comments`, null).catch(() => []);
    } else {
      proofState.home = await proofCall("GET", "/api/v1/proof/home", null);
    }
    proofState.failed = false;
    proofState.error = null;
  } catch (error) {
    proofState.failed = true;
    proofState.error = playCleanError(error);
  }
  proofState.loading = false;
  // A refresh pass never wipes what the member is in the middle of typing.
  const typing = document.activeElement && /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName) && document.activeElement.closest("#page");
  const typed = [...document.querySelectorAll("#proof-say, #proof-ev-note, #proof-ev-url, #proof-reopen-note, #proof-reopen-url")].some((i) => i.value);
  if (typing || typed) return;
  proofPaint();
}

async function proofAct(method, path, body, done) {
  try {
    const answer = await proofCall(method, path, body);
    proofState.note = done || "";
    proofState.noteTone = "ok";
    return answer;
  } catch (error) {
    proofState.note = playCleanError(error);
    proofState.noteTone = "warn";
    return null;
  }
}

function bindProofFace() {
  const P = window.ProofLib;
  const $ = (id) => document.getElementById(id);
  const claim = proofState.claim;
  const base = claim ? `/api/v1/proof/claims/${encodeURIComponent(claim.claim_id)}` : "";
  const warn = (words) => { proofState.note = words; proofState.noteTone = "warn"; proofPaint(); };
  $("proof-ask")?.addEventListener("click", () => { window.location.hash = "#/proof/ask"; });
  $("proof-cancel")?.addEventListener("click", () => { window.location.hash = "#/proof"; });
  $("proof-ask-send")?.addEventListener("click", async () => {
    const built = P.claimBody({ text: $("proof-text").value, context: $("proof-context").value, plaza_post_id: $("proof-post").value });
    if (built.error) return warn(built.error);
    const made = await proofAct("POST", "/api/v1/proof/claims", built.body, "Your claim is in. Bring the first evidence.");
    if (made) { proofState.claim = made; window.location.hash = `#/proof/${made.claim_id}`; } else { proofPaint(); }
  });
  const search = () => { proofState.query = $("proof-q").value.trim(); proofState.book = null; proofPaint(); loadProofFace(); };
  $("proof-q-go")?.addEventListener("click", search);
  $("proof-q")?.addEventListener("keydown", (e) => { if (e.key === "Enter") search(); });
  if (!claim) return;
  const take = (answer) => { if (answer) proofState.claim = answer; proofPaint(); };
  document.querySelectorAll("[data-proof-vote]").forEach((b) => b.addEventListener("click", async () => {
    take(await proofAct("POST", `${base}/vote`, { vote: b.getAttribute("data-proof-vote") }, "Your vote is in."));
  }));
  document.querySelectorAll("[data-proof-solid]").forEach((b) => b.addEventListener("click", async () => {
    const on = b.getAttribute("data-on") === "1";
    take(await proofAct("POST", `${base}/evidence/${encodeURIComponent(b.getAttribute("data-proof-solid"))}/solid`, { solid: !on }, on ? "Mark taken back." : "Marked solid."));
  }));
  $("proof-ev-send")?.addEventListener("click", async () => {
    const built = P.evidenceBody({ kind: $("proof-ev-kind").value, url: $("proof-ev-url").value, note: $("proof-ev-note").value });
    if (built.error) return warn(built.error);
    take(await proofAct("POST", `${base}/evidence`, built.body, "Evidence added."));
  });
  $("proof-reopen-send")?.addEventListener("click", async () => {
    const built = P.reopenBody({ kind: $("proof-reopen-kind").value, url: $("proof-reopen-url").value, note: $("proof-reopen-note").value });
    if (built.error) return warn(built.error);
    take(await proofAct("POST", `${base}/reopen`, built.body, "Reopened. The old stamp stays in the history."));
  });
  $("proof-stamp-send")?.addEventListener("click", async () => {
    const built = P.stampBody({ verdict: $("proof-verdict").value, note: $("proof-stamp-note").value, key_evidence: [...document.querySelectorAll("[data-proof-key]:checked")].map((i) => i.getAttribute("data-proof-key")) });
    if (built.error) return warn(built.error);
    take(await proofAct("POST", `${base}/stamp`, built.body, "Stamped."));
  });
  $("proof-say-send")?.addEventListener("click", async () => {
    const said = await proofAct("POST", `${base}/comments`, { body: $("proof-say").value }, "Said.");
    if (said) proofState.thread = [...(proofState.thread || []), said];
    proofPaint();
  });
}

function bindMailFace() {
  const repaint = () => {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderMailFace(); bindMailFace(); dp0AfterRender("mail"); }
  };
  document.getElementById("mail-back")?.addEventListener("click", () => {
    mailState.letter = null;
    repaint();
    loadMailFace(); // the read marked it seen; the list should say so
  });
  document.getElementById("mail-reply")?.addEventListener("click", () => {
    const letter = mailState.letter;
    if (!letter) return;
    mailState.draftTo = FacesLib.mailReplyAddress(letter.from);
    mailState.draftSubject = FacesLib.mailReplySubject(letter.subject);
    mailState.draftBody = "";
    mailState.letter = null;
    if (mailState.folder !== "INBOX") {
      mailState.folder = "INBOX";
      mailState.inbox = null;
      repaint();
      loadMailFace();
    } else {
      repaint();
    }
  });
  document.getElementById("mail-folder-in")?.addEventListener("click", () => {
    mailState.folder = "INBOX";
    mailState.inbox = null;
    repaint();
    loadMailFace();
  });
  document.getElementById("mail-folder-sent")?.addEventListener("click", () => {
    mailState.folder = "Sent";
    mailState.inbox = null;
    repaint();
    loadMailFace();
  });
  document.getElementById("mail-refresh")?.addEventListener("click", () => {
    mailState.inbox = null;
    repaint();
    loadMailFace();
  });
  document.querySelectorAll("[data-mail-uid]").forEach((item) => {
    item.addEventListener("click", async () => {
      const uid = Number(item.getAttribute("data-mail-uid"));
      try {
        mailState.letter = await dp0Faces().mailLetter(uid, mailState.folder);
        mailState.error = null;
      } catch (error) {
        mailState.error = playCleanError(error);
      }
      repaint();
    });
  });
  const keepDraft = () => {
    mailState.draftTo = document.getElementById("mail-to")?.value ?? mailState.draftTo;
    mailState.draftSubject = document.getElementById("mail-subject")?.value ?? mailState.draftSubject;
    mailState.draftBody = document.getElementById("mail-body")?.value ?? mailState.draftBody;
  };
  ["mail-to", "mail-subject", "mail-body"].forEach((id) => {
    document.getElementById(id)?.addEventListener("input", keepDraft);
  });
  document.getElementById("mail-send")?.addEventListener("click", async () => {
    keepDraft();
    const to = mailState.draftTo.trim();
    if (!to || !mailState.draftBody.trim()) { mailState.note = !to ? "Write who the letter is for first: the To box is empty." : "Write the letter first: the letter box is empty."; mailState.noteTone = "err"; repaint(); return; }
    try {
      const sent = await dp0Faces().mailSend(to, mailState.draftSubject.trim(), mailState.draftBody);
      if (!sent.sent) throw new Error("The letter could not be sent.");
      // The draft clears only when the letter is on the road;
      // a refusal keeps it (the boards precedent).
      mailState.draftTo = "";
      mailState.draftSubject = "";
      mailState.draftBody = "";
      mailState.note = FacesLib.MAIL_SENT_WORDS;
      mailState.noteTone = "ok";
      mailState.error = null;
      mailState.inbox = null;
      repaint();
      loadMailFace();
    } catch (error) {
      mailState.note = playCleanError(error);
      mailState.noteTone = "err";
      repaint();
    }
  });
  if (FacesLib.loadGate(mailState, !!(mailState.inbox || mailState.letter), Date.now())) loadMailFace();
}

/* ---------------- Run 7 — the Planner face (My Lists) ----------------
 *
 * The member's own lists and habits, over the Core planner roads
 * whose pure heart stands in faces.js. The room follows the Mail
 * face's idiom: name + one plain sentence at the top, every
 * control labelled in words, a refusal keeps the draft and speaks
 * the Core's own sentence, and after any mutation the list is
 * RE-READ — mutation answers vary, a fresh reading never lies.
 * The Calendar view is a pure shaping over the same planner data
 * (faces.js plannerMonthView / plannerAgendaForDay); no new roads.
 */

let plannerState = {
  lists: null,          // FacesLib.plannerListsView
  detail: null,         // FacesLib.plannerDetailView for the open list
  selectedListId: null,
  allEntries: null,     // every item across lists, for the calendar
  view: "lists",        // "lists" | "calendar"
  calYear: 0,
  calMonth: 0,
  calDay: null,         // the calendar day standing open (a stamp)
  loading: false,
  failed: false,
  retryAt: 0,
  error: null,
  note: "",
  noteTone: "",
  newListName: "",
  newListKind: "list",
  renameDraft: null,    // the open list's name while renaming
  editingItemId: null,  // the item the form is editing, when it is
  formWords: "",
  formDue: "",
  formRemind: "",
  formRepeat: "none",
  formWeekdays: [],
};

function plannerToday() {
  return FacesLib.plannerTodayStamp(Date.now());
}

function plannerRepaint() {
  const el = document.getElementById("page");
  if (el && currentPage() === "mylists") {
    el.innerHTML = renderPlannerFace();
    bindPlannerFace();
    dp0AfterRender("mylists");
  }
}

async function plannerReload(keepNote) {
  if (plannerState.loading) return;
  plannerState.loading = true;
  try {
    const faces = dp0Faces();
    const today = plannerToday();
    plannerState.lists = await faces.plannerLists(today);
    plannerState.failed = false;
    plannerState.error = null;
    if (plannerState.selectedListId
      && !plannerState.lists.lists.some((list) => list.id === plannerState.selectedListId)) {
      plannerState.selectedListId = null;
      plannerState.detail = null;
      plannerState.editingItemId = null;
    }
    if (plannerState.selectedListId) {
      plannerState.detail = await faces.plannerList(plannerState.selectedListId, today);
    }
    if (plannerState.view === "calendar") {
      const entries = [];
      for (const list of plannerState.lists.lists) {
        const detail = list.id === plannerState.selectedListId && plannerState.detail
          ? plannerState.detail
          : await faces.plannerList(list.id, today);
        for (const item of detail.items) entries.push(item);
      }
      plannerState.allEntries = entries;
    }
  } catch (error) {
    plannerState.failed = true;
    plannerState.error = playCleanError(error);
  }
  plannerState.loading = false;
  if (!keepNote) { plannerState.note = ""; plannerState.noteTone = ""; }
  plannerRepaint();
}

/** Run one planner mutation, then re-read the world — the house
 *  rule for this face. A refusal keeps the form and says why. */
async function plannerMutate(work) {
  try {
    await work(dp0Faces());
    plannerState.error = null;
    await plannerReload(true);
  } catch (error) {
    plannerState.note = playCleanError(error);
    plannerState.noteTone = "err";
    plannerRepaint();
  }
}

function plannerWeekdayTogglesHtml(selected) {
  return `<div class="item-actions" role="group" aria-label="Days of the week">${FacesLib.PLANNER_WEEKDAY_SHORT.map((name, day) => {
    // Toggles stand in Monday-first reading order; the wire keeps
    // 0=Sunday..6=Saturday.
    const wireDay = (day + 1) % 7;
    const on = (selected || []).includes(wireDay);
    return `<button class="btn${on ? " btn-on" : ""}" type="button" data-pl-weekday="${wireDay}" aria-pressed="${on}">${name}</button>`;
  }).join("")}</div>
  <p class="hint">Days this habit stands on. None picked means every day.</p>`;
}

function plannerItemFormHtml(list) {
  const editing = plannerState.editingItemId
    ? (plannerState.detail ? plannerState.detail.items.find((item) => item.id === plannerState.editingItemId) : null)
    : null;
  const habit = list.isHabits;
  return `
    <h2 class="section-title">${editing ? "Change this item" : "Add an item"}</h2>
    <div class="form-note ${escapeHtml(plannerState.noteTone)}" id="pl-note">${escapeHtml(plannerState.note)}</div>
    <label class="field"><span>Words</span><input type="text" id="pl-words" value="${escapeHtml(plannerState.formWords)}" /></label>
    ${habit ? plannerWeekdayTogglesHtml(plannerState.formWeekdays) : `
    <label class="field"><span>Due</span><input type="datetime-local" id="pl-due" value="${escapeHtml(plannerState.formDue)}" /></label>
    <label class="field"><span>Remind me</span><input type="datetime-local" id="pl-remind" value="${escapeHtml(plannerState.formRemind)}" /></label>
    <label class="field"><span>Repeat</span><select id="pl-repeat">${FacesLib.PLANNER_REPEAT_CHOICES.map((choice) => `<option value="${choice}"${plannerState.formRepeat === choice ? " selected" : ""}>${choice === "none" ? "Does not repeat" : choice === "daily" ? "Every day" : "Every week"}</option>`).join("")}</select></label>`}
    <div class="item-actions" style="margin-top:10px">
      <button class="btn" id="pl-item-save">${editing ? "Save the change" : "Add the item"}</button>
      ${editing ? `<button class="btn" id="pl-item-cancel">Stop changing</button>` : ""}
    </div>`;
}

function plannerStonesHtml(item) {
  const stones = FacesLib.plannerHabitStones(item, plannerToday());
  return `<span class="pl-stones" aria-label="The last fourteen days">${stones.map((stone) => `<span class="pl-stone${stone.done ? " done" : ""}${stone.stands ? "" : " off"}${stone.isToday ? " today" : ""}" title="${escapeHtml(stone.stamp)}"></span>`).join("")}</span>`;
}

function plannerDetailHtml() {
  const detail = plannerState.detail;
  if (!plannerState.selectedListId) {
    return `<p class="hint">Pick a list above to see what stands in it.</p>`;
  }
  if (!detail || !detail.list) {
    return plannerState.failed
      ? `<p class="hint fetch-fail">That list could not be fetched.</p>`
      : `<p class="hint">The list is being fetched&hellip;</p>`;
  }
  const list = detail.list;
  const items = detail.items.length === 0
    ? `<p class="hint">${escapeHtml(FacesLib.PLANNER_NO_ITEMS_WORDS)}</p>`
    : `<div class="item-list">${detail.items.map((item) => `
      <div class="item">
        <div class="item-title"><span>${escapeHtml(item.words)}</span>${item.done ? `<span class="badge ok">${list.isHabits ? "Done today" : "Done"}</span>` : ""}</div>
        ${list.isHabits ? `<div class="item-meta">${plannerStonesHtml(item)}</div>
        <div class="item-meta">${item.weekdays.length ? `Stands on ${item.weekdays.map((d) => FacesLib.PLANNER_WEEKDAY_SHORT[d]).join(", ")}` : "Stands every day"}</div>` : `
        <div class="item-meta">${item.dueAt ? `Due ${escapeHtml(FacesLib.mailDateWords(item.dueAt))}` : "No due time"}${item.remindAt ? ` · Remind ${escapeHtml(FacesLib.mailDateWords(item.remindAt))}` : ""}${item.repeat !== "none" ? ` · Repeats ${item.repeat === "daily" ? "every day" : "every week"}` : ""}</div>`}
        <div class="item-actions">
          ${list.isHabits
            ? (item.doneToday ? `<button class="btn" data-pl-undo="${escapeHtml(item.id)}">Undo today</button>` : `<button class="btn" data-pl-done="${escapeHtml(item.id)}">Done today</button>`)
            : (item.done ? `<button class="btn" data-pl-undo="${escapeHtml(item.id)}">Mark not done</button>` : `<button class="btn" data-pl-done="${escapeHtml(item.id)}">Mark done</button>`)}
          <button class="btn" data-pl-edit="${escapeHtml(item.id)}">Change</button>
          <button class="btn" data-pl-remove-item="${escapeHtml(item.id)}">Remove</button>
        </div>
      </div>`).join("")}</div>`;
  return `
    <h2 class="section-title">${escapeHtml(list.name)}</h2>
    <label class="field"><span>List name</span><input type="text" id="pl-rename" value="${escapeHtml(plannerState.renameDraft != null ? plannerState.renameDraft : list.name)}" /></label>
    <div class="item-actions">
      <button class="btn" id="pl-rename-save">Rename the list</button>
      <button class="btn" id="pl-list-remove">Remove the list</button>
    </div>
    ${items}
    ${plannerItemFormHtml(list)}`;
}

function plannerCalendarHtml() {
  const now = new Date();
  if (!plannerState.calYear) { plannerState.calYear = now.getFullYear(); plannerState.calMonth = now.getMonth(); }
  const view = FacesLib.plannerMonthView(plannerState.calYear, plannerState.calMonth, plannerState.allEntries || [], plannerToday());
  const agendaDay = plannerState.calDay || plannerToday();
  const agenda = FacesLib.plannerAgendaForDay(plannerState.allEntries || [], agendaDay);
  const entryById = new Map((plannerState.allEntries || []).map((item) => [item.id, item]));
  return `
    <h2 class="section-title">${escapeHtml(view.monthName)} ${view.year}</h2>
    <div class="item-actions">
      <button class="btn" id="pl-cal-prev">Month before</button>
      <button class="btn" id="pl-cal-today">This month</button>
      <button class="btn" id="pl-cal-next">Month after</button>
    </div>
    <table class="pl-cal"><thead><tr>${FacesLib.PLANNER_WEEKDAY_SHORT.map((name) => `<th>${name}</th>`).join("")}</tr></thead>
    <tbody>${view.weeks.map((week) => `<tr>${week.map((cell) => cell === null ? `<td class="pl-cal-off"></td>` : `<td><button class="btn pl-cal-day${cell.isToday ? " btn-on" : ""}${cell.stamp === agendaDay ? " pl-cal-picked" : ""}" type="button" data-pl-day="${escapeHtml(cell.stamp)}">${cell.day}${cell.dueCount ? ` · ${cell.dueCount} due` : ""}${cell.habitCount ? ` · ${cell.habitCount} habit${cell.habitCount === 1 ? "" : "s"}` : ""}</button></td>`).join("")}</tr>`).join("")}</tbody></table>
    <h2 class="section-title">That day: ${escapeHtml(agendaDay)}</h2>
    ${agenda.due.length === 0 && agenda.habits.length === 0 ? emptyHintHtml(`Nothing stands on that day.`) : `<div class="item-list">
      ${agenda.due.map((item) => `<div class="item" data-pl-agenda="${escapeHtml(item.id)}" style="cursor:pointer"><div class="item-title"><span>${escapeHtml(item.words)}</span><span class="badge neutral">Due</span></div><div class="item-meta">Pick it to change it.</div></div>`).join("")}
      ${agenda.habits.map((item) => `<div class="item" data-pl-agenda="${escapeHtml(item.id)}" style="cursor:pointer"><div class="item-title"><span>${escapeHtml(item.words)}</span><span class="badge ${item.doneThatDay ? "ok" : "neutral"}">${item.doneThatDay ? "Done that day" : "Habit"}</span></div><div class="item-meta">Pick it to change it.</div></div>`).join("")}
    </div>`}
    ${plannerState.editingItemId && entryById.get(plannerState.editingItemId) ? plannerItemFormHtml({ isHabits: entryById.get(plannerState.editingItemId).isHabit }) : ""}`;
}

function renderPlannerFace() {
  const lists = plannerState.lists;
  let body = "";
  if (!lists) {
    body = plannerState.failed
      ? `<p class="hint fetch-fail">Your lists could not be fetched.</p>`
      : `<p class="hint">Your lists are being fetched&hellip;</p>`;
  } else {
    const inCalendar = plannerState.view === "calendar";
    body = `
      <div class="item-actions">
        <button class="btn" id="pl-view-lists">${inCalendar ? "" : "▸ "}Lists</button>
        <button class="btn" id="pl-view-cal">${inCalendar ? "▸ " : ""}Calendar</button>
        <button class="btn" id="pl-refresh">Ask again</button>
      </div>
      ${inCalendar ? plannerCalendarHtml() : `
      <h2 class="section-title">Your lists</h2>
      ${lists.lists.length === 0 ? `<p class="hint">${escapeHtml(FacesLib.PLANNER_EMPTY_WORDS)}</p>` : `<div class="item-list">${lists.lists.map((list) => `
        <div class="item" data-pl-list="${escapeHtml(list.id)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(list.name)}</span><span class="badge ${plannerState.selectedListId === list.id ? "warn" : "neutral"}">${list.isHabits ? "Habits" : "List"} · ${list.open} open</span></div>
        </div>`).join("")}</div>`}
      ${plannerDetailHtml()}
      <h2 class="section-title">Make a list</h2>
      <label class="field"><span>List name</span><input type="text" id="pl-new-name" value="${escapeHtml(plannerState.newListName)}" /></label>
      <label class="field"><span>Kind</span><select id="pl-new-kind">
        <option value="list"${plannerState.newListKind === "list" ? " selected" : ""}>A plain list</option>
        <option value="habits"${plannerState.newListKind === "habits" ? " selected" : ""}>A habits list</option>
      </select></label>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="pl-list-create">Make the list</button>
      </div>`}`;
  }
  return `
    <h1 class="page-title">My Lists</h1>
    <p class="page-sub">${escapeHtml(FacesLib.PLANNER_INTRO)}</p>
    ${plannerState.error ? roomErrorHtml(plannerState.error) : ""}
    ${body}
  `;
}

function plannerStartEdit(item) {
  plannerState.editingItemId = item.id;
  plannerState.formWords = item.words;
  plannerState.formDue = FacesLib.plannerLocalInputValue(item.dueAt);
  plannerState.formRemind = FacesLib.plannerLocalInputValue(item.remindAt);
  plannerState.formRepeat = item.repeat;
  plannerState.formWeekdays = [...item.weekdays];
  plannerState.note = "";
  plannerState.noteTone = "";
}

function plannerClearForm() {
  plannerState.editingItemId = null;
  plannerState.formWords = "";
  plannerState.formDue = "";
  plannerState.formRemind = "";
  plannerState.formRepeat = "none";
  plannerState.formWeekdays = [];
}

function bindPlannerFace() {
  const keepForm = () => {
    const words = document.getElementById("pl-words");
    if (words) plannerState.formWords = words.value;
    const due = document.getElementById("pl-due");
    if (due) plannerState.formDue = due.value;
    const remind = document.getElementById("pl-remind");
    if (remind) plannerState.formRemind = remind.value;
    const repeat = document.getElementById("pl-repeat");
    if (repeat) plannerState.formRepeat = repeat.value;
  };
  ["pl-words", "pl-due", "pl-remind", "pl-repeat"].forEach((id) => {
    document.getElementById(id)?.addEventListener("input", keepForm);
    document.getElementById(id)?.addEventListener("change", keepForm);
  });
  document.getElementById("pl-new-name")?.addEventListener("input", (event) => { plannerState.newListName = event.target.value; });
  document.getElementById("pl-new-kind")?.addEventListener("change", (event) => { plannerState.newListKind = event.target.value; });
  document.getElementById("pl-rename")?.addEventListener("input", (event) => { plannerState.renameDraft = event.target.value; });

  document.getElementById("pl-view-lists")?.addEventListener("click", () => { plannerState.view = "lists"; plannerRepaint(); });
  document.getElementById("pl-view-cal")?.addEventListener("click", () => { plannerState.view = "calendar"; plannerReload(); });
  document.getElementById("pl-refresh")?.addEventListener("click", () => { plannerReload(); });

  document.querySelectorAll("[data-pl-list]").forEach((row) => {
    row.addEventListener("click", () => {
      plannerState.selectedListId = row.getAttribute("data-pl-list");
      plannerState.detail = null;
      plannerState.renameDraft = null;
      plannerClearForm();
      plannerReload();
    });
  });

  document.getElementById("pl-list-create")?.addEventListener("click", async () => {
    const name = plannerState.newListName.trim();
    if (!name) { plannerState.note = "Write the new list's name first: the List name box is empty."; plannerState.noteTone = "err"; plannerRepaint(); return; }
    await plannerMutate(async (faces) => {
      const made = await faces.plannerCreateList(name, plannerState.newListKind);
      plannerState.newListName = "";
      if (made && made.id) { plannerState.selectedListId = made.id; plannerState.renameDraft = null; }
      plannerState.note = "The list stands.";
      plannerState.noteTone = "ok";
    });
  });
  document.getElementById("pl-rename-save")?.addEventListener("click", async () => {
    const name = (plannerState.renameDraft != null ? plannerState.renameDraft : "").trim();
    if (!name) { plannerState.note = "Write the list's new name first: the List name box is empty."; plannerState.noteTone = "err"; plannerRepaint(); return; }
    if (!plannerState.selectedListId) return;
    await plannerMutate(async (faces) => {
      await faces.plannerRenameList(plannerState.selectedListId, name, plannerToday());
      plannerState.renameDraft = null;
      plannerState.note = "The list is renamed.";
      plannerState.noteTone = "ok";
    });
  });
  document.getElementById("pl-list-remove")?.addEventListener("click", async () => {
    if (!plannerState.selectedListId) return;
    if (!confirm("Remove this list and everything in it? This cannot be undone.")) return;
    const id = plannerState.selectedListId;
    await plannerMutate(async (faces) => {
      await faces.plannerRemoveList(id);
      plannerState.selectedListId = null;
      plannerState.detail = null;
      plannerState.renameDraft = null;
      plannerClearForm();
    });
  });

  document.querySelectorAll("[data-pl-weekday]").forEach((toggle) => {
    toggle.addEventListener("click", () => {
      keepForm();
      const day = Number(toggle.getAttribute("data-pl-weekday"));
      plannerState.formWeekdays = plannerState.formWeekdays.includes(day)
        ? plannerState.formWeekdays.filter((d) => d !== day)
        : [...plannerState.formWeekdays, day];
      plannerRepaint();
    });
  });

  document.getElementById("pl-item-save")?.addEventListener("click", async () => {
    keepForm();
    const words = plannerState.formWords.trim();
    if (!words) { plannerState.note = "Write the item's words first: the Words box is empty."; plannerState.noteTone = "err"; plannerRepaint(); return; }
    const dueAt = FacesLib.plannerUnixFromInput(plannerState.formDue);
    const remindAt = FacesLib.plannerUnixFromInput(plannerState.formRemind);
    if (plannerState.editingItemId) {
      const id = plannerState.editingItemId;
      await plannerMutate(async (faces) => {
        await faces.plannerEditItem(id, {
          words,
          dueAt,
          remindAt,
          repeat: plannerState.formRepeat,
          weekdays: plannerState.formWeekdays,
        });
        plannerClearForm();
        plannerState.note = "The change stands.";
        plannerState.noteTone = "ok";
      });
    } else if (plannerState.selectedListId) {
      const listId = plannerState.selectedListId;
      // In the calendar view the form edits only; an add there has
      // no list standing open, so it never fires from that view.
      await plannerMutate(async (faces) => {
        await faces.plannerAddItem(listId, {
          words,
          dueAt,
          remindAt,
          repeat: plannerState.formRepeat,
          weekdays: plannerState.formWeekdays,
        });
        plannerClearForm();
        plannerState.note = "The item stands in the list.";
        plannerState.noteTone = "ok";
      });
    }
  });
  document.getElementById("pl-item-cancel")?.addEventListener("click", () => { plannerClearForm(); plannerRepaint(); });

  document.querySelectorAll("[data-pl-done]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-pl-done");
      await plannerMutate(async (faces) => { await faces.plannerDone(id, plannerToday()); });
    });
  });
  document.querySelectorAll("[data-pl-undo]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-pl-undo");
      await plannerMutate(async (faces) => { await faces.plannerUndone(id, plannerToday()); });
    });
  });
  document.querySelectorAll("[data-pl-remove-item]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      if (!confirm("Remove this item? This cannot be undone.")) return;
      const id = btn.getAttribute("data-pl-remove-item");
      if (plannerState.editingItemId === id) plannerClearForm();
      await plannerMutate(async (faces) => { await faces.plannerRemoveItem(id); });
    });
  });
  const openEdit = (item) => {
    if (item.listId && item.listId !== plannerState.selectedListId) {
      plannerState.selectedListId = item.listId;
      plannerState.detail = null;
      plannerState.renameDraft = null;
    }
    plannerStartEdit(item);
    plannerReload(true);
  };
  document.querySelectorAll("[data-pl-edit]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const item = plannerState.detail && plannerState.detail.items.find((entry) => entry.id === btn.getAttribute("data-pl-edit"));
      if (item) { plannerStartEdit(item); plannerRepaint(); }
    });
  });
  document.querySelectorAll("[data-pl-agenda]").forEach((row) => {
    row.addEventListener("click", () => {
      const item = (plannerState.allEntries || []).find((entry) => entry.id === row.getAttribute("data-pl-agenda"));
      if (item) openEdit(item);
    });
  });

  document.getElementById("pl-cal-prev")?.addEventListener("click", () => {
    plannerState.calMonth -= 1;
    if (plannerState.calMonth < 0) { plannerState.calMonth = 11; plannerState.calYear -= 1; }
    plannerRepaint();
  });
  document.getElementById("pl-cal-next")?.addEventListener("click", () => {
    plannerState.calMonth += 1;
    if (plannerState.calMonth > 11) { plannerState.calMonth = 0; plannerState.calYear += 1; }
    plannerRepaint();
  });
  document.getElementById("pl-cal-today")?.addEventListener("click", () => {
    const now = new Date();
    plannerState.calYear = now.getFullYear();
    plannerState.calMonth = now.getMonth();
    plannerState.calDay = plannerToday();
    plannerRepaint();
  });
  document.querySelectorAll("[data-pl-day]").forEach((btn) => {
    btn.addEventListener("click", () => { plannerState.calDay = btn.getAttribute("data-pl-day"); plannerRepaint(); });
  });

  if (FacesLib.loadGate(plannerState, !!(plannerState.lists || plannerState.detail), Date.now())) plannerReload();
}

/* ---------------- Run 9 (Lane A wave 2) — the Contacts face (My Contacts) ----------------
 *
 * The member's own private address book, over the Core contacts
 * roads whose pure heart stands in faces.js. The room follows
 * the Planner face's idiom: name + one plain sentence at the
 * top, every control labelled in words, a visible way back (the
 * rail and the Crown never leave), a refusal keeps the draft and
 * speaks the Core's own sentence, and after any mutation the
 * book is RE-READ. The search reads names on this desk only.
 * The desktop has no phone book of its own to import — the
 * import lives on the phone; a book imported there syncs here
 * through the Core like everything else of the member's.
 */

let contactsState = {
  book: null,           // FacesLib.contactsView
  loading: false,
  failed: false,
  retryAt: 0,
  error: null,
  note: "",
  noteTone: "",
  query: "",
  editingId: null,      // the contact the form is changing, when it is
  formName: "",
  formPhones: "",
  formEmails: "",
  formAddress: "",
  formNote: "",
};

function contactsRepaint() {
  const el = document.getElementById("page");
  if (el && currentPage() === "contacts") {
    el.innerHTML = renderContactsFace();
    bindContactsFace();
    dp0AfterRender("contacts");
  }
}

async function contactsReload(keepNote) {
  if (contactsState.loading) return;
  contactsState.loading = true;
  try {
    contactsState.book = await dp0Faces().contactsList();
    contactsState.failed = false;
    contactsState.error = null;
    if (contactsState.editingId
      && !contactsState.book.contacts.some((contact) => contact.id === contactsState.editingId)) {
      contactsClearForm();
    }
  } catch (error) {
    contactsState.failed = true;
    contactsState.error = playCleanError(error);
  }
  contactsState.loading = false;
  if (!keepNote) { contactsState.note = ""; contactsState.noteTone = ""; }
  contactsRepaint();
}

/** Run one contacts mutation, then re-read the book — the house
 *  rule for this face. A refusal keeps the form and says why. */
async function contactsMutate(work) {
  try {
    await work(dp0Faces());
    contactsState.error = null;
    await contactsReload(true);
  } catch (error) {
    contactsState.note = playCleanError(error);
    contactsState.noteTone = "err";
    contactsRepaint();
  }
}

function contactsLinesToEntries(text) {
  const seen = new Set();
  const out = [];
  for (const line of String(text || "").split("\n")) {
    const entry = line.trim();
    if (entry && !seen.has(entry)) { seen.add(entry); out.push(entry); }
  }
  return out;
}

function contactsFormHtml() {
  const editing = contactsState.editingId != null;
  return `
    <h2 class="section-title">${editing ? "Change this contact" : "Add a contact"}</h2>
    <div class="form-note ${escapeHtml(contactsState.noteTone)}" id="ct-note">${escapeHtml(contactsState.note)}</div>
    <label class="field"><span>Name</span><input type="text" id="ct-name" value="${escapeHtml(contactsState.formName)}" /></label>
    <label class="field"><span>Phone numbers, one on each line</span><textarea id="ct-phones" rows="3">${escapeHtml(contactsState.formPhones)}</textarea></label>
    <label class="field"><span>Email addresses, one on each line</span><textarea id="ct-emails" rows="3">${escapeHtml(contactsState.formEmails)}</textarea></label>
    <label class="field"><span>Address</span><input type="text" id="ct-address" value="${escapeHtml(contactsState.formAddress)}" /></label>
    <label class="field"><span>Note</span><textarea id="ct-note-field" rows="3">${escapeHtml(contactsState.formNote)}</textarea></label>
    <div class="item-actions" style="margin-top:10px">
      <button class="btn" id="ct-save">${editing ? "Save the change" : "Add the contact"}</button>
      ${editing ? `<button class="btn" id="ct-cancel">Stop changing</button>
      <button class="btn" id="ct-remove">Remove this contact</button>` : ""}
    </div>`;
}

function renderContactsFace() {
  const book = contactsState.book;
  let body = "";
  if (!book) {
    body = contactsState.failed
      ? `<p class="hint fetch-fail">Your contacts could not be fetched.</p>`
      : `<p class="hint">Your contacts are being fetched&hellip;</p>`;
  } else {
    const shown = FacesLib.contactsFilterByName(book.contacts, contactsState.query);
    body = `
      <div class="item-actions">
        <button class="btn" id="ct-refresh">Ask again</button>
      </div>
      <p class="hint">${escapeHtml(FacesLib.contactsCountWords(book.contacts.length))}</p>
      <label class="field"><span>Search your contacts by name</span><input type="text" id="ct-query" value="${escapeHtml(contactsState.query)}" /></label>
      ${book.contacts.length === 0 ? `<p class="hint">${escapeHtml(FacesLib.CONTACTS_EMPTY_WORDS)}</p>`
        : shown.length === 0 ? `<p class="hint">${escapeHtml(FacesLib.CONTACTS_NO_MATCH_WORDS)}</p>`
        : `<div class="item-list">${shown.map((contact) => `
        <div class="item" data-ct-open="${escapeHtml(contact.id)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(contact.name)}</span></div>
          ${contact.phones.length ? `<div class="item-meta">${escapeHtml(contact.phones.join(" · "))}</div>` : ""}
          ${contact.emails.length ? `<div class="item-meta">${escapeHtml(contact.emails.join(" · "))}</div>` : ""}
          ${contact.address ? `<div class="item-meta">${escapeHtml(contact.address)}</div>` : ""}
          ${contact.note ? `<div class="item-meta">${escapeHtml(contact.note)}</div>` : ""}
          <div class="item-meta">Pick it to change it.</div>
        </div>`).join("")}</div>`}
      ${contactsFormHtml()}`;
  }
  return `
    <h1 class="page-title">Address book</h1>
    <p class="page-sub">${escapeHtml(FacesLib.CONTACTS_INTRO)}</p>
    ${contactsState.error ? roomErrorHtml(contactsState.error) : ""}
    ${body}
  `;
}

function contactsStartEdit(contact) {
  contactsState.editingId = contact.id;
  contactsState.formName = contact.name;
  contactsState.formPhones = contact.phones.join("\n");
  contactsState.formEmails = contact.emails.join("\n");
  contactsState.formAddress = contact.address || "";
  contactsState.formNote = contact.note || "";
  contactsState.note = "";
  contactsState.noteTone = "";
}

function contactsClearForm() {
  contactsState.editingId = null;
  contactsState.formName = "";
  contactsState.formPhones = "";
  contactsState.formEmails = "";
  contactsState.formAddress = "";
  contactsState.formNote = "";
}

function bindContactsFace() {
  const keepForm = () => {
    const name = document.getElementById("ct-name");
    if (name) contactsState.formName = name.value;
    const phones = document.getElementById("ct-phones");
    if (phones) contactsState.formPhones = phones.value;
    const emails = document.getElementById("ct-emails");
    if (emails) contactsState.formEmails = emails.value;
    const address = document.getElementById("ct-address");
    if (address) contactsState.formAddress = address.value;
    const note = document.getElementById("ct-note-field");
    if (note) contactsState.formNote = note.value;
  };
  ["ct-name", "ct-phones", "ct-emails", "ct-address", "ct-note-field"].forEach((id) => {
    document.getElementById(id)?.addEventListener("input", keepForm);
  });
  document.getElementById("ct-query")?.addEventListener("input", (event) => {
    contactsState.query = event.target.value;
    // Repaint the list only — rebuilding the whole face would
    // drop the search field's focus on every letter.
    contactsRepaintPreservingQuery();
  });
  document.getElementById("ct-refresh")?.addEventListener("click", () => { contactsReload(); });

  document.querySelectorAll("[data-ct-open]").forEach((row) => {
    row.addEventListener("click", () => {
      const contact = contactsState.book
        ? contactsState.book.contacts.find((entry) => entry.id === row.getAttribute("data-ct-open"))
        : null;
      if (contact) { contactsStartEdit(contact); contactsRepaint(); }
    });
  });

  document.getElementById("ct-save")?.addEventListener("click", async () => {
    keepForm();
    const name = contactsState.formName.trim();
    if (!name) {
      contactsState.note = "A contact needs a name.";
      contactsState.noteTone = "err";
      contactsRepaint();
      return;
    }
    const input = {
      name,
      phones: contactsLinesToEntries(contactsState.formPhones),
      emails: contactsLinesToEntries(contactsState.formEmails),
      address: contactsState.formAddress,
      note: contactsState.formNote,
    };
    if (contactsState.editingId) {
      const id = contactsState.editingId;
      await contactsMutate(async (faces) => {
        await faces.contactsEdit(id, input);
        contactsClearForm();
        contactsState.note = "The change stands.";
        contactsState.noteTone = "ok";
      });
    } else {
      await contactsMutate(async (faces) => {
        await faces.contactsCreate(input);
        contactsClearForm();
        contactsState.note = "The contact stands in your book.";
        contactsState.noteTone = "ok";
      });
    }
  });
  document.getElementById("ct-cancel")?.addEventListener("click", () => { contactsClearForm(); contactsRepaint(); });
  document.getElementById("ct-remove")?.addEventListener("click", async () => {
    if (!contactsState.editingId) return;
    if (!confirm("Remove this contact? This cannot be undone.")) return;
    const id = contactsState.editingId;
    await contactsMutate(async (faces) => {
      await faces.contactsRemove(id);
      contactsClearForm();
      contactsState.note = "The contact is removed.";
      contactsState.noteTone = "ok";
    });
  });

  if (FacesLib.loadGate(contactsState, !!contactsState.book, Date.now())) contactsReload();
}

/** Repaint for a search keystroke: the full face re-renders,
 *  then the search field takes its focus and caret back. */
function contactsRepaintPreservingQuery() {
  const queryEl = document.getElementById("ct-query");
  const caret = queryEl ? queryEl.selectionStart : null;
  contactsRepaint();
  const again = document.getElementById("ct-query");
  if (again) {
    again.focus();
    if (caret != null) { try { again.setSelectionRange(caret, caret); } catch { /* older engines */ } }
  }
}

/* ---------------- Run 7 — the Notifications inbox face ----------------
 *
 * The member's own notifications, newest first, over the member
 * roads whose pure heart stands in faces.js. The Tauri poller
 * that raises OS notifications from the local road is untouched;
 * this is the reading room for the same news. The home door's
 * unread count reads this face's standing whenever it stands.
 */

let inboxState = {
  inbox: null,          // FacesLib.notificationsView
  loading: false,
  failed: false,
  retryAt: 0,
  error: null,
  note: "",
  noteTone: "",
};

function inboxUnreadCount() {
  return FacesLib.notificationUnreadCount(inboxState.inbox, state.notifications);
}

function inboxRepaint() {
  // The doors carry the unread count too — repaint them from the
  // same standing so a mark-read or dismiss moves every count at
  // once, with no reload.
  renderWardRail._last = null;
  renderWardRail(currentPage());
  setBell();
  const el = document.getElementById("page");
  if (el && currentPage() === "inbox") {
    el.innerHTML = renderInboxFace();
    bindInboxFace();
    dp0AfterRender("inbox");
  }
}

async function loadInboxFace() {
  if (inboxState.loading) return;
  inboxState.loading = true;
  try {
    inboxState.inbox = await dp0Faces().notificationsInbox();
    inboxState.failed = false;
    inboxState.error = null;
  } catch (error) {
    inboxState.failed = true;
    inboxState.error = playCleanError(error);
  }
  inboxState.loading = false;
  inboxRepaint();
}

/* An intentional empty state (2026-12-06 pass): a little Xu, ONE plain
 * sentence, ONE clear action. The sentence is the room's own words —
 * never changed here; the action is a labelled control or link. */
function emptyStateHtml(sentence, actionHtml, size) {
  return `<div class="empty-state${size === "compact" ? " compact" : ""}" role="status"><svg viewBox="0 0 100 100" aria-hidden="true"><use href="#xu-symbol" width="100" height="100"></use></svg><p>${escapeHtml(sentence)}</p>${actionHtml || ""}</div>`;
}

/* The same designed empty state for the faces that already hold their
 * words as HTML (entities, escaped names): the sentence is passed in
 * escaped, and it is never reworded here. Always the compact form —
 * these sit inside a face's own list. */
function emptyHintHtml(sentenceHtml) {
  return `<div class="empty-state compact" role="status"><svg viewBox="0 0 100 100" aria-hidden="true"><use href="#xu-symbol" width="100" height="100"></use></svg><p>${sentenceHtml}</p></div>`;
}

function renderInboxFace() {
  const inbox = inboxState.inbox;
  let body = "";
  if (!inbox) {
    body = inboxState.failed
      ? `<p class="hint fetch-fail">Your notifications could not be fetched.</p>`
      : `<p class="hint">Your notifications are being fetched&hellip;</p>`;
  } else if (inbox.items.length === 0) {
    body = emptyStateHtml(FacesLib.NOTIFICATIONS_EMPTY_WORDS, `<button class="btn" id="inbox-refresh">Ask again</button>`);
  } else {
    body = `
      <div class="item-actions">
        <button class="btn" id="inbox-refresh">Ask again</button>
        ${inbox.unread ? `<button class="btn" id="inbox-read-all">Mark all as read</button>` : ""}
      </div>
      <div class="form-note ${escapeHtml(inboxState.noteTone)}" id="inbox-note">${escapeHtml(inboxState.note)}</div>
      <div class="item-list">${inbox.items.map((entry) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(entry.summary || entry.kind || "A notification")}</span><span class="badge ${entry.read ? "neutral" : "warn"}">${entry.read ? "Read" : "New"}</span></div>
          <div class="item-meta">${escapeHtml(entry.label || "NOTICE")}${entry.sourceIdentity ? ` · from ${escapeHtml(entry.sourceIdentity)}` : ""} · ${escapeHtml(FacesLib.mailDateWords(entry.createdAtUnix))}</div>
          <div class="item-actions">
            ${entry.target ? `<button class="btn" data-inbox-open="${escapeHtml(entry.target.action)}" data-inbox-value="${escapeHtml(entry.target.value)}">${escapeHtml(entry.target.words)}</button>` : ""}
            ${entry.read ? "" : `<button class="btn" data-inbox-read="${escapeHtml(entry.id)}">Mark as read</button>`}
            <button class="btn" data-inbox-dismiss="${escapeHtml(entry.id)}">Dismiss</button>
          </div>
        </div>`).join("")}</div>`;
  }
  return `
    <h1 class="page-title">Tidings</h1>
    <p class="page-sub">${escapeHtml(FacesLib.NOTIFICATIONS_INTRO)}</p>
    ${inboxState.error ? roomErrorHtml(inboxState.error) : ""}
    ${body}
  `;
}

/** Walk a notification's honest tap-through: the pure heart in
 *  faces.js named the target; here the named face is stood up on
 *  it — the Talk conversation with that member, the room itself,
 *  the Ivy video or creator page, or the planner list. A kind
 *  with no target never renders this hand at all. */
async function inboxOpenTarget(btn) {
  const action = btn.getAttribute("data-inbox-open");
  const value = btn.getAttribute("data-inbox-value") || "";
  if (action === "talk") {
    talkState.selected = value;
    talkState.draftTo = value;
    window.location.hash = "#/talk";
  } else if (action === "room") {
    // Tavern (a framed room) opens this room: the hand-off key is read on
    // its first look, or by its storage listener when it already stands.
    tavernOpenRoom(value);
  } else if (action === "ivy-video") {
    window.location.hash = "#/ward/ivy";
    ivyPlayVideo(value);
  } else if (action === "ivy-creator") {
    window.location.hash = "#/ward/ivy";
    ivyOpenCreator(value);
  } else if (action === "planner-list") {
    if (value) {
      plannerState.selectedListId = value;
      plannerState.detail = null;
    }
    window.location.hash = "#/mylists";
    plannerReload();
  }
}

function bindInboxFace() {
  document.getElementById("inbox-refresh")?.addEventListener("click", () => { inboxState.inbox = null; inboxRepaint(); loadInboxFace(); });
  document.getElementById("inbox-read-all")?.addEventListener("click", async () => {
    try {
      const unread = (inboxState.inbox ? inboxState.inbox.items : []).filter((entry) => !entry.read);
      for (const entry of unread) await dp0Faces().notificationRead(entry.id);
      inboxState.note = "All are read.";
      inboxState.noteTone = "ok";
      inboxState.error = null;
    } catch (error) {
      inboxState.note = playCleanError(error);
      inboxState.noteTone = "err";
    }
    loadInboxFace();
  });
  document.querySelectorAll("[data-inbox-read]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      try {
        await dp0Faces().notificationRead(btn.getAttribute("data-inbox-read"));
        inboxState.error = null;
      } catch (error) {
        inboxState.note = playCleanError(error);
        inboxState.noteTone = "err";
      }
      loadInboxFace();
    });
  });
  document.querySelectorAll("[data-inbox-open]").forEach((btn) => {
    btn.addEventListener("click", () => { inboxOpenTarget(btn); });
  });
  document.querySelectorAll("[data-inbox-dismiss]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      try {
        await dp0Faces().notificationDismiss(btn.getAttribute("data-inbox-dismiss"));
        inboxState.error = null;
      } catch (error) {
        inboxState.note = playCleanError(error);
        inboxState.noteTone = "err";
      }
      loadInboxFace();
    });
  });
  if (FacesLib.loadGate(inboxState, !!inboxState.inbox, Date.now())) loadInboxFace();
}

/** The home doors for the member's own rooms: My Lists and the
 *  Notifications inbox stand beside the butterfly, labelled in
 *  words — they are the member's own rooms, not butterfly spaces,
 *  so they never join the grid. */
function renderHomeDoors() {
  const unread = inboxUnreadCount();
  const me = state.identity?.identity;
  const pending = (state.relationships || []).filter((r) => r.state === "proposed" && r.party_b_identity === me).length;
  const door = (href, words, count) => `<a href="${href}">${words}${count ? ` <span class="count">${count}</span>` : ""}</a>`;
  return `<nav class="home-doors" aria-label="More than the butterfly">
    ${door("#/inbox", "Tidings", unread ? `${unread} new` : "")}
    ${door("#/contacts", "Kin")}
    ${door("#/mylists", "My Lists")}
    ${door("#/kin", "My people", pending ? `${pending} waiting` : "")}
    ${door("#/aerial", "Live TV")}
    ${door("#/search", "Search")}
    ${door("#/lantern", "Web browser")}
    ${door("#/modules", "All 33 as a list")}
    ${door("#/arrange", "Arrange my butterfly")}
    ${door("#/house", "This computer")}
  </nav>`;
}

/* ---------------- the Talk face — space 1 ----------------
 *
 * One person, spoken to directly, over the LIVE Core roads
 * (core/src/routes/messages.rs): GET/POST /api/v1/talk and the
 * voice-note media road. The pure heart — the send body, the
 * fuse choices, the thread shapes — is faces.js, proven by the
 * node tests; everything here is state, rendering, and binding,
 * in the Mail face's idiom (b303347): a refusal keeps the draft,
 * the Core's own sentences are spoken whole, and nothing is
 * presented as sent until the Core says it stands.
 *
 * Family rules ride exactly as the Core speaks them: the fuse
 * picker stands only for a member the Core's /accounts/me does
 * NOT call a family account (the phone's family Talk shows no
 * picker either), and a family refusal — of a fuse, or of a
 * contact — arrives as the Core's sentence and is shown whole.
 */

let talkState = {
  thread: null,         // FacesLib.talkThreadView
  standing: null,       // FacesLib.talkStandingView {member, isFamily}
  selected: null,       // the other party whose thread stands open
  loading: false,
  failed: false,
  error: null,
  note: "",
  noteTone: "",
  draftTo: "",
  draftBody: "",
  vanish: null,         // the fuse in hand: null (stays) or seconds
  attachment: null,     // {id, mime} — a voice note ready to ride
  revealed: new Set(),  // collapsed message ids the reader opened
};
const talkMediaCache = new Map(); // media id -> object URL
let talkRecorder = null; // {recorder, chunks, mime} while recording

function talkFusePickerHtml() {
  const standing = talkState.standing;
  if (!standing) {
    return `<p class="hint">Checking whose version of Talk this is&hellip;</p>`;
  }
  if (standing.isFamily) {
    return `<p class="hint">${escapeHtml(FacesLib.TALK_FAMILY_VANISH_WORDS)}</p>`;
  }
  const chips = FacesLib.TALK_VANISH_CHOICES.map((choice) => {
    const active = talkState.vanish === choice.seconds;
    return `<button type="button" class="talk-fuse-chip${active ? " active" : ""}" data-talk-fuse="${choice.seconds === null ? "" : choice.seconds}" aria-pressed="${active}">${escapeHtml(choice.label)}</button>`;
  }).join("");
  const chosen = FacesLib.TALK_VANISH_CHOICES.find((c) => c.seconds === talkState.vanish);
  return `<div class="talk-fuse"><span class="talk-fuse-label">How long these words stand</span><div class="talk-fuse-chips">${chips}</div><span class="hint">${talkState.vanish === null ? "This message stays." : `This message vanishes after ${escapeHtml((chosen && chosen.label || "").toLowerCase())}.`}</span></div>`;
}

function talkMessageHtml(message, me) {
  const outgoing = message.from === me;
  if (message.system) {
    return `<div class="talk-system">${escapeHtml(message.body)}</div>`;
  }
  if (message.removed) {
    return `<div class="talk-msg ${outgoing ? "out" : "in"} talk-removed"><span class="hint">Removed by the Table: its words are withheld.</span></div>`;
  }
  const voice = message.attachment
    ? `<div class="talk-voice" data-talk-voice-slot="${escapeHtml(message.attachment.id)}"><button type="button" class="btn small" data-talk-voice="${escapeHtml(message.attachment.id)}">Hear the voice note</button> <span class="hint">${escapeHtml(message.attachment.mime)} · ${formatBytes(message.attachment.sizeBytes)}</span></div>`
    : "";
  const proposal = message.proposal
    ? `<div class="hint">A proposal rides on this message${message.proposal.stone ? `: its stone: ${escapeHtml(message.proposal.stone)}` : ""}.</div>`
    : "";
  const vanish = message.vanishWords ? `<div class="hint">${escapeHtml(message.vanishWords)}</div>` : "";
  let body = "";
  if (message.collapsed && !talkState.revealed.has(message.id)) {
    body = `<div class="hint">The Ten Marks have collapsed this message.</div><button type="button" class="btn small" data-talk-reveal="${message.id}">Read it anyway</button>`;
  } else {
    body = `${message.body ? `<p style="white-space:pre-wrap">${escapeHtml(message.body)}</p>` : ""}${voice}${proposal}`;
  }
  return `<div class="talk-msg ${outgoing ? "out" : "in"}">
    <div class="talk-msg-meta">${escapeHtml(outgoing ? "You" : message.from)} · ${escapeHtml(FacesLib.mailDateWords(message.sentAtUnix))}</div>
    ${body}${vanish}</div>`;
}

function talkAvatarHtml(name) {
  const letter = escapeHtml(String(name || "?").trim().charAt(0).toUpperCase() || "?");
  let hue = 0;
  for (const ch of String(name || "")) hue = (hue * 31 + ch.charCodeAt(0)) % 360;
  return `<span class="talk-avatar" style="--hue:${hue}" aria-hidden="true">${letter}</span>`;
}

/* UI v2 (founder 2026-12-16: "this should feel like a phone app"):
 * a messenger: conversations on the left, the open conversation on the
 * right as bubbles, and the composer pinned to the bottom with mic,
 * attach, the disappearing timer and send. Every control keeps its id,
 * so the bindings below are unchanged. */
function renderTalkFace() {
  const thread = talkState.thread;
  const me = thread ? thread.member : (talkState.standing ? talkState.standing.member : "");
  const icon = (name, size) => (window.MacksieIcons ? window.MacksieIcons.uiIconSvg(name, size || 20) : "");
  if (!thread) {
    const waiting = talkState.failed
      ? `<p class="hint fetch-fail">Your words could not be fetched.</p>`
      : `<p class="hint">Your words are being fetched&hellip;</p>`;
    return `${talkTabsHtml("talk")}<div class="talk-app talk-app-empty"><header class="module-head"><div><h1 class="page-title">Talk</h1><p class="page-sub">${escapeHtml(FacesLib.TALK_INTRO)}</p></div></header>${renderCoreBanner()}${talkState.error ? roomErrorHtml(talkState.error) : ""}${waiting}</div>`;
  }
  const threads = FacesLib.talkThreadsView(thread, me);
  const composingNew = !!talkState.composingNew || threads.length === 0;
  const selected = composingNew ? null : (threads.find((t) => t.with === talkState.selected) || threads[0] || null);
  if (selected && talkState.selected !== selected.with) talkState.selected = selected.with;
  const list = threads.length === 0
    ? `<p class="talk-list-empty">No conversations yet.</p>`
    : threads.map((t) => `
        <button type="button" class="talk-row${selected && t.with === selected.with ? " talk-thread-active" : ""}" data-talk-thread="${escapeHtml(t.with)}">
          ${talkAvatarHtml(t.with)}
          <span class="talk-row-text"><strong>${escapeHtml(t.with)}</strong><span>${t.lastOutgoing ? "You: " : ""}${escapeHtml(t.lastBody || "Voice note")}</span></span>
          <span class="talk-row-count" aria-label="${t.count} messages">${t.count}</span>
        </button>`).join("");
  const recorderSupported = typeof window !== "undefined" && !!window.MediaRecorder && !!(navigator.mediaDevices && navigator.mediaDevices.getUserMedia);
  const head = selected
    ? `<div class="talk-convo-who">${talkAvatarHtml(selected.with)}<div><strong>${escapeHtml(selected.with)}</strong><span>${selected.messages.length} message${selected.messages.length === 1 ? "" : "s"}</span></div></div>`
    : `<label class="talk-to-field"><span>To</span><input type="text" id="talk-to" placeholder="Name a member" value="${escapeHtml(talkState.draftTo)}" autocomplete="off" /></label>`;
  const messages = selected
    ? `<div class="talk-thread">${selected.messages.map((m) => talkMessageHtml(m, me)).join("")}</div>`
    : `<div class="talk-thread talk-thread-new"><p class="hint">Write the first words below.</p></div>`;
  const voice = talkState.attachment
    ? `<span class="talk-chip">${icon("mic", 16)} Voice note ready <button type="button" class="talk-chip-x" id="talk-voice-drop" aria-label="Set the voice note aside">${icon("close", 14)}</button></span>`
    : "";
  const mic = talkState.attachment ? "" : recorderSupported
    ? `<button type="button" class="talk-icon-btn" id="talk-voice-record" title="Record a voice note" aria-label="Record a voice note">${icon("mic")}</button><span class="sr-only" id="talk-voice-status">A note is spoken as m4a or ogg, up to 3 MB.</span>`
    : "";
  const attach = talkState.attachment ? "" : `<label class="talk-icon-btn talk-voice-file" title="Choose a recording (m4a or ogg)">${icon("attach")}<input type="file" id="talk-voice-file" accept="audio/mp4,audio/ogg,.m4a,.ogg" /></label>`;
  const fuse = `<details class="talk-fuse-pop"${talkState.vanish !== null && talkState.vanish !== undefined ? " data-on" : ""}><summary class="talk-icon-btn" title="Disappearing messages" aria-label="How long these words stand">${icon("timer")}</summary><div class="talk-fuse-sheet">${talkFusePickerHtml()}</div></details>`;
  return `${talkTabsHtml("talk")}
    <div class="talk-app">
      <aside class="talk-list" aria-label="Conversations">
        <div class="talk-list-head">
          <h1 class="page-title">Talk</h1>
          <button type="button" class="talk-icon-btn" id="talk-refresh" title="Check for new messages" aria-label="Check for new messages">${icon("search", 18)}</button>
          <button type="button" class="talk-new-btn" id="talk-new" title="New message">+ New</button>
        </div>
        <div class="talk-rows">${list}</div>
      </aside>
      <section class="talk-convo" aria-label="${selected ? `Conversation with ${escapeHtml(selected.with)}` : "New message"}">
        <header class="talk-convo-head">${head}</header>
        ${renderCoreBanner()}
        ${talkState.error ? roomErrorHtml(talkState.error) : ""}
        ${messages}
        <footer class="talk-composer">
          <div class="form-note ${escapeHtml(talkState.noteTone)}" id="talk-note">${escapeHtml(talkState.note)}</div>
          ${selected ? `<input type="hidden" id="talk-to" value="${escapeHtml(selected.with)}" />` : ""}
          ${voice}
          <div class="talk-compose-row">
            ${attach}${fuse}
            <textarea id="talk-body" rows="1" aria-label="Your message" placeholder="Message${selected ? ` ${escapeHtml(selected.with)}` : ""}">${escapeHtml(talkState.draftBody)}</textarea>
            ${mic}
            <button type="button" class="talk-send-btn" id="talk-send" aria-label="Send">${icon("send", 18)}</button>
          </div>
        </footer>
      </section>
    </div>
  `;
}

async function loadTalkFace() {
  if (talkState.loading) return;
  talkState.loading = true;
  try {
    const faces = dp0Faces();
    if (!talkState.standing) {
      try { talkState.standing = await faces.talkStanding(); } catch { /* the picker waits for the standing; Talk itself still loads */ }
    }
    talkState.thread = await faces.talkThread();
    talkState.failed = false;
    talkState.error = null;
  } catch (error) {
    talkState.failed = true;
    talkState.error = playCleanError(error);
  }
  talkState.loading = false;
  if (currentPage() === "talk") {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderTalkFace(); bindTalkFace(); dp0AfterRender("talk"); }
  }
}

/** Play one voice note's bytes, fetched through the member
 *  session's binary road — the Library's pattern. A note whose
 *  bytes do not come back says so in words, in its slot. */
async function playTalkVoice(mediaId, slot) {
  if (talkMediaCache.has(mediaId)) {
    slot.innerHTML = `<audio controls autoplay src="${talkMediaCache.get(mediaId)}"></audio>`;
    return;
  }
  const token = dp0.session ? dp0.session.accessToken() : null;
  if (!token) { slot.innerHTML = `<span class="hint">Sign in to hear this note.</span>`; return; }
  slot.innerHTML = `<span class="hint">Fetching the recording&hellip;</span>`;
  try {
    const response = await dp0Invoke("session_binary_request", { method: "GET", path: FacesLib.talkMediaPath(mediaId), body: null, token });
    if (!response || !Array.isArray(response.bytes)) throw new Error("no bytes");
    const url = URL.createObjectURL(new Blob([new Uint8Array(response.bytes)], { type: response.content_type || "audio/mp4" }));
    talkMediaCache.set(mediaId, url);
    slot.innerHTML = `<audio controls autoplay src="${url}"></audio>`;
  } catch {
    slot.innerHTML = `<span class="hint">That recording could not be fetched.</span>`;
  }
}

async function talkUploadBlob(blob, mime) {
  const base64 = await readSliceBase64(blob);
  const uploaded = await dp0Faces().talkUploadVoice(base64, mime);
  if (!uploaded.id) throw new Error("The Core did not name that recording.");
  talkState.attachment = { id: uploaded.id, mime: uploaded.mime };
  talkState.note = "Voice note ready: it rides with your words when you send.";
  talkState.noteTone = "ok";
}

function bindTalkFace() {
  const repaint = () => {
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderTalkFace(); bindTalkFace(); dp0AfterRender("talk"); }
  };
  const keepDraft = () => {
    talkState.draftTo = document.getElementById("talk-to")?.value ?? talkState.draftTo;
    talkState.draftBody = document.getElementById("talk-body")?.value ?? talkState.draftBody;
  };
  ["talk-to", "talk-body"].forEach((id) => {
    document.getElementById(id)?.addEventListener("input", keepDraft);
  });
  document.getElementById("talk-new")?.addEventListener("click", () => {
    keepDraft();
    talkState.composingNew = true;
    talkState.selected = null;
    talkState.draftTo = "";
    repaint();
    document.getElementById("talk-to")?.focus();
  });
  const talkBody = document.getElementById("talk-body");
  if (talkBody) {
    const grow = () => { talkBody.style.height = "auto"; talkBody.style.height = `${Math.min(talkBody.scrollHeight, 160)}px`; };
    talkBody.addEventListener("input", grow);
    grow();
    talkBody.addEventListener("keydown", (event) => {
      if (event.key === "Enter" && !event.shiftKey) { event.preventDefault(); document.getElementById("talk-send")?.click(); }
    });
  }
  const thread = document.querySelector(".talk-thread");
  if (thread) thread.scrollTop = thread.scrollHeight;
  document.querySelectorAll("[data-talk-thread]").forEach((item) => {
    item.addEventListener("click", () => {
      keepDraft();
      talkState.selected = item.getAttribute("data-talk-thread");
      talkState.composingNew = false;
      talkState.draftTo = talkState.selected;
      repaint();
    });
  });
  document.querySelectorAll("[data-talk-fuse]").forEach((chip) => {
    chip.addEventListener("click", () => {
      keepDraft();
      const raw = chip.getAttribute("data-talk-fuse");
      talkState.vanish = raw === "" || raw === null ? null : Number(raw);
      repaint();
    });
  });
  document.querySelectorAll("[data-talk-reveal]").forEach((button) => {
    button.addEventListener("click", () => {
      talkState.revealed.add(Number(button.getAttribute("data-talk-reveal")));
      repaint();
    });
  });
  document.querySelectorAll("[data-talk-voice]").forEach((button) => {
    button.addEventListener("click", () => {
      const slot = button.closest("[data-talk-voice-slot]");
      if (slot) playTalkVoice(button.getAttribute("data-talk-voice"), slot);
    });
  });
  document.getElementById("talk-refresh")?.addEventListener("click", () => {
    talkState.thread = null;
    repaint();
    loadTalkFace();
  });
  document.getElementById("talk-voice-drop")?.addEventListener("click", () => {
    talkState.attachment = null;
    repaint();
  });
  document.getElementById("talk-voice-file")?.addEventListener("change", async (event) => {
    const file = event.target.files && event.target.files[0];
    if (!file) return;
    keepDraft();
    try {
      await talkUploadBlob(file, file.type || "audio/ogg");
    } catch (error) {
      talkState.note = playCleanError(error);
      talkState.noteTone = "err";
    }
    repaint();
  });
  const recordButton = document.getElementById("talk-voice-record");
  recordButton?.addEventListener("click", async () => {
    if (talkRecorder) {
      talkRecorder.recorder.stop();
      return;
    }
    const status = document.getElementById("talk-voice-status");
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      const mime = ["audio/mp4", "audio/ogg;codecs=opus", "audio/ogg"].find((m) => window.MediaRecorder.isTypeSupported(m)) || "";
      if (!mime) {
        stream.getTracks().forEach((t) => t.stop());
        if (status) status.textContent = "This device cannot record a voice note in a shape Talk carries (m4a or ogg).";
        return;
      }
      const recorder = new window.MediaRecorder(stream, { mimeType: mime });
      const chunks = [];
      recorder.addEventListener("dataavailable", (e) => { if (e.data && e.data.size) chunks.push(e.data); });
      recorder.addEventListener("stop", async () => {
        stream.getTracks().forEach((t) => t.stop());
        const blob = new Blob(chunks, { type: mime });
        talkRecorder = null;
        keepDraft();
        try {
          await talkUploadBlob(blob, mime);
        } catch (error) {
          talkState.note = playCleanError(error);
          talkState.noteTone = "err";
        }
        repaint();
      });
      talkRecorder = { recorder, chunks, mime };
      recorder.start();
      recordButton.textContent = "Stop and keep the note";
      if (status) status.textContent = "Recording… speak, then press Stop.";
    } catch (error) {
      if (status) status.textContent = `The microphone did not open: ${playCleanError(error)}`;
    }
  });
  document.getElementById("talk-send")?.addEventListener("click", async () => {
    keepDraft();
    const to = (talkState.composingNew ? (document.getElementById("talk-to")?.value || talkState.draftTo) : (talkState.selected || talkState.draftTo) || "").trim();
    const bodyText = talkState.draftBody;
    if (!to) { talkState.note = "Name the member these words are for."; talkState.noteTone = "err"; repaint(); return; }
    if (!bodyText.trim() && !talkState.attachment) { talkState.note = "Write a word first, or record a voice note."; talkState.noteTone = "err"; repaint(); return; }
    try {
      const sent = await dp0Faces().talkSend(to, bodyText, talkState.vanish, talkState.attachment ? talkState.attachment.id : null);
      if (!sent || !sent.id) throw new Error("The Core gave no answer about that message.");
      // The draft clears only when the words stand on the road;
      // a refusal keeps it whole (the Mail precedent).
      talkState.draftBody = "";
      talkState.attachment = null;
      talkState.vanish = null;
      talkState.selected = to;
      talkState.composingNew = false;
      talkState.note = "Sent. Your message is on its way.";
      talkState.noteTone = "ok";
      talkState.error = null;
      talkState.thread = null;
      repaint();
      loadTalkFace();
    } catch (error) {
      talkState.note = playCleanError(error);
      talkState.noteTone = "err";
      repaint();
    }
  });
  if (FacesLib.loadGate(talkState, !!talkState.thread, Date.now())) loadTalkFace();
}

/* ------------------------------------------------------------------ *
 *  DP0 — the Big Picture layer: gamepad focus, the on-screen
 *  keyboard, and the member session. The shell stays thin (KIT-WALL:
 *  rooms are kits); everything here is the frame every room inherits.
 * ------------------------------------------------------------------ */

const dp0 = {
  engine: null,
  poller: null,
  session: null,
  focusedEl: null,
  tabbing: false, // Round 14 — a Tab keydown is in flight
  pointing: false, // Round 14 — a mouse press is in flight
  drawerTrapped: false, // Round 18 — the launcher drawer holds a focus trap
  osk: null, // {model, dom, target, original}
  dialog: null, // overlay element while a dialog stands
};

function dp0Visible(el) {
  if (!el || el.disabled) return false;
  // De-klunk: dp0Collect runs this over every focusable on every render,
  // and getComputedStyle per element forced a style flush each time.
  // checkVisibility answers the same question (rendered, visible) in
  // one native pass; engines without it keep the computed-style road.
  if (typeof el.checkVisibility === "function") {
    return el.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true });
  }
  const rects = el.getClientRects();
  if (!rects.length) return false;
  const style = window.getComputedStyle(el);
  return style.visibility !== "hidden" && style.display !== "none";
}

function dp0KeyFor(el, seen) {
  const base = el.id || el.getAttribute("href") || el.dataset.oskKey
    || (el.textContent || "").trim().slice(0, 28) || el.tagName;
  let key = `bp:${base}`;
  let n = 2;
  while (seen.has(key)) { key = `bp:${base}#${n}`; n += 1; }
  seen.add(key);
  return key;
}

/** Collect the room's focusables in DOM order with live rectangles. */
function dp0Collect(extraRoot) {
  const selector = "a[href], button:not([disabled]), input:not([disabled]), select, textarea, [data-focusable]";
  const roots = [document.querySelector(".systembar"), document.getElementById("page"),
    document.querySelector(".ward-sidebar"), document.querySelector(".bottom-dock"),
    document.getElementById("ward-drawer")];
  if (extraRoot) roots.push(extraRoot);
  const seen = new Set();
  const items = [];
  const els = new Set();
  for (const root of roots) {
    if (!root) continue;
    if (root.matches && root.matches(selector) && dp0Visible(root)) els.add(root);
    root.querySelectorAll(selector).forEach((el) => { if (dp0Visible(el)) els.add(el); });
  }
  for (const el of els) {
    const rect = el.getBoundingClientRect();
    items.push({
      id: dp0KeyFor(el, seen),
      rect: { x: rect.x, y: rect.y, w: Math.max(rect.width, 1), h: Math.max(rect.height, 1) },
      el,
      oskKey: el.dataset ? el.dataset.oskKey : undefined,
    });
  }
  return items;
}

function dp0KeepsFocus(el) {
  return !!el && document.contains(el) && document.activeElement === el;
}

function dp0ApplyFocus(item) {
  // Round 13 — a quiet pass leaves the marker on a shell control that still holds DOM focus
  if (dp0.quiet && dp0.focusedEl && dp0KeepsFocus(dp0.focusedEl)) return;
  if (dp0.focusedEl) dp0.focusedEl.classList.remove("bp-focused");
  if (dp0.quiet) { dp0.focusedEl = null; return; } // Round 11 — routine pass, nothing was focused
  dp0.focusedEl = item ? item.el : null;
  if (item && item.el) {
    item.el.classList.add("bp-focused");
    item.el.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (typeof item.el.focus === "function") item.el.focus({ preventScroll: true });
  }
}

// Round 14 — mark the control Tab or a mouse press just focused (no-op otherwise:
// script and timer focus keep their own paths).
function dp0InputFocus(el) {
  // Round 16 — Shift+Tab out of the room: its key events never reach the shell, so the
  // shell control focus lands on is marked because the room just handed focus back
  const handBack = !!dp0.fromFrame && !!el && !(el.classList && el.classList.contains("ward-frame"));
  if (handBack) dp0.fromFrame = false;
  if (!(dp0.tabbing || dp0.pointing || handBack) || !dp0.engine || dp0.quiet || dp0.osk || !el || el === document.body) return;
  const hit = dp0Collect(dp0.dialog).find((it) => it.el === el);
  if (!hit) { dp0ApplyFocus(null); return; }
  if (!dp0.engine.focus(hit.id)) dp0ApplyFocus(hit);
}

// Round 11 — true when a rebuild of `page` took nothing the member was on:
// focus rests on the body, or on a control outside the page that survives.
function dp0QuietFocus(page) {
  const a = document.activeElement;
  if (!a || a === document.body || a === document.documentElement) return true;
  return !page.contains(a) && document.contains(a);
}

function dp0AfterRender(route, opts) {
  if (!dp0.engine) return;
  if (dp0.dialog || dp0.osk) return; // a trap owns focus right now
  // Round 8 — a routine re-render of the SAME route must not pull focus out
  // of a framed room the member is working in (setRoom would move it to the
  // first shell control every ten seconds).
  const held = document.activeElement;
  if (held && held.classList && held.classList.contains("ward-frame")
    && (route || currentPage()) === dp0.engine.room()) return;
  // Round 11 — quiet: the engine re-registers the room's controls (so pad/arrow
  // keys work) but DOM focus and scroll stay put; real navigation, first load
  // and Tab entry never pass quiet and keep the first-control behaviour.
  dp0.quiet = !!(opts && opts.quiet);
  try { dp0.engine.setRoom(route || currentPage(), dp0Collect()); } finally { dp0.quiet = false; }
}

/** Open a focus-trapped dialog. Every dialog that flows through here
 *  gains the same way out (clarity law, in-app too): a visible
 *  labelled CLOSE button that always works with the mouse, a
 *  backdrop click that leaves (unless the dialog is marked sticky —
 *  then a note inside says leaving finishes nothing and the labelled
 *  buttons are the road), and an Escape handler on the overlay itself
 *  so Escape lands even when a text field inside holds focus. The
 *  focus trap stays exactly as it was for controller/keyboard users:
 *  every road out still goes through dp0CloseDialog / the trap pop. */
function dp0OpenDialog(overlay) {
  const policy = window.MacksieShellChrome
    ? window.MacksieShellChrome.dialogPolicy(overlay.dataset?.dialogKind, overlay.dataset?.dialogSticky === "true")
    : { closeLabel: "\u2715 CLOSE", backdropDismiss: true, sticky: false };
  const dialog = overlay.querySelector(".bp-dialog");
  if (dialog && !dialog.querySelector(".dp0-dialog-close")) {
    // The dialog's own children move into a scrolling body, so the
    // CLOSE control pinned to the dialog's corner can never scroll
    // out of sight (screenshot proof, STEP 2 lane: an absolutely
    // positioned button inside the scrolling dialog scrolled away
    // with its content).
    const body = document.createElement("div");
    body.className = "bp-dialog-body";
    while (dialog.firstChild) body.appendChild(dialog.firstChild);
    dialog.appendChild(body);
    const close = document.createElement("button");
    close.type = "button";
    close.className = "dp0-dialog-close";
    close.textContent = policy.closeLabel;
    close.setAttribute("aria-label", "Close this dialog");
    close.addEventListener("click", () => dp0CloseDialog());
    dialog.appendChild(close);
    if (policy.sticky) {
      const note = document.createElement("p");
      note.className = "bp-dialog-note";
      note.textContent = "Leaving here finishes nothing. Use the labelled buttons to finish, or CLOSE to leave without finishing.";
      const head = body.querySelector("h2");
      if (head) head.after(note); else body.prepend(note);
    }
  }
  overlay.addEventListener("click", (event) => {
    if (event.target === overlay && policy.backdropDismiss) dp0CloseDialog();
  });
  overlay.addEventListener("keydown", (event) => {
    if (event.key === "Escape") { event.preventDefault(); dp0CloseDialog(); }
  });
  document.body.appendChild(overlay);
  dp0.dialog = overlay;
  const items = dp0Collect(overlay);
  dp0.engine.setRoom(currentPage(), items, false);
  const ids = items.filter((item) => overlay.contains(item.el)).map((item) => item.id);
  dp0.engine.pushTrap(ids, () => {
    overlay.remove();
    if (dp0.dialog === overlay) dp0.dialog = null;
    dp0AfterRender(currentPage());
  });
}

function dp0CloseDialog() {
  if (dp0.engine && dp0.engine.trapDepth()) dp0.engine.popTrap();
}

/* ---------------- the on-screen keyboard ---------------- */

function dp0OpenKeyboard(target) {
  if (dp0.osk || !target) return;
  // Founder ruling 2026-12-01: the on-screen keyboard is for Android
  // TV and touchscreens only — in the desktop shell it must never
  // summon, whatever field is focused. Every summon path funnels
  // through here (the click handler below, the focus engine's
  // activation, and MacksieDP0.openKeyboard), so this one gate is
  // the whole law: MacksieOSK.keyboardSummonAllowed answers false
  // whenever the desktop (Tauri) shell is present, and on any
  // fine-pointer surface without touch; TV / touch-first surfaces
  // keep the behaviour they had.
  if (
    !window.MacksieOSK ||
    !window.MacksieOSK.keyboardSummonAllowed(window.MacksieOSK.detectKeyboardEnv(window))
  ) {
    return;
  }
  const original = target.value || "";
  const model = window.MacksieOSK.createKeyboardModel(original, (text) => {
    target.value = text;
    target.dispatchEvent(new Event("input", { bubbles: true }));
    if (dp0.osk) dp0.osk.dom.sync();
  });
  const built = window.MacksieOSK.buildKeyboardDom(document, model, null);
  document.body.appendChild(built.overlay);
  dp0.osk = { model, dom: built, target, original };
  // The keyboard's own layout geometry drives the spatial walk — the
  // engine sees the grid exactly as the model lays it out.
  const pageItems = dp0Collect();
  const keyItems = built.keys.map(({ id, key, rect, el }) => ({
    id: `osk:${key}`, rect, el, oskKey: key,
  }));
  dp0.engine.setRoom(currentPage(), pageItems.concat(keyItems), false);
  dp0.engine.pushTrap(keyItems.map((item) => item.id), () => {
    built.overlay.remove();
    const wasOsk = dp0.osk;
    dp0.osk = null;
    if (wasOsk && wasOsk.cancelled) {
      wasOsk.target.value = wasOsk.original;
      wasOsk.target.dispatchEvent(new Event("input", { bubbles: true }));
    }
    dp0AfterRender(currentPage());
  });
}

function dp0PressOskKey(item) {
  if (!dp0.osk) return;
  const result = dp0.osk.model.press(item.oskKey);
  if (result === "done") dp0CloseDialog();
  else if (result === "cancel") { dp0.osk.cancelled = true; dp0CloseDialog(); }
}

/* ---------------- the member session ---------------- */

function dp0Invoke(command, args) {
  const invoke = window.__TAURI_INTERNALS__?.invoke;
  return invoke ? invoke(command, args || {}) : null;
}

async function dp0SessionRequest(method, path, body, token) {
  const viaShell = dp0Invoke("session_request", { method, path, body: body || null, token: token || null });
  if (viaShell) return viaShell;
  const response = await fetch(`http://127.0.0.1:7331${path}`, {
    method,
    headers: { "Content-Type": "application/json", ...(token ? { Authorization: `Bearer ${token}` } : {}) },
    body: body ? JSON.stringify(body) : undefined,
  });
  const data = await response.json().catch(() => null);
  if (!response.ok) throw new Error((data && data.error) || `HTTP ${response.status}`);
  return data;
}

function dp0UpdateCrown(member) {
  const chip = document.getElementById("crown-member");
  const name = document.getElementById("crown-member-name");
  const sub = document.getElementById("crown-member-sub");
  if (!chip || !name || !sub) return;
  if (member && member.troll) {
    chip.dataset.state = "out";
    name.textContent = "Save";
    sub.textContent = "your account";
    chip.title = "Everybody here is a troll unless they sit at the Round Table. Save your account with a name and a password to keep your things under your name.";
  } else if (member) {
    chip.dataset.state = "in";
    name.textContent = titleWord(member.displayName || member.accountName);
    sub.textContent = "";
    chip.title = "Your account";
  } else {
    chip.dataset.state = "out";
    name.textContent = "Sign in";
    sub.textContent = "";
  }
}

function dp0SignInDialog() {
  const overlay = document.createElement("div");
  overlay.className = "bp-dialog-overlay";
  overlay.dataset.dialogKind = "signin";
  overlay.innerHTML = `<section class="bp-dialog lz-signin" role="dialog" aria-modal="true" aria-labelledby="dp0-login-title">
    <h2 id="dp0-login-title">Sign in</h2>
    <p>Your name and password. They go only to your own Macksie and
    nowhere else.</p>
    <form id="dp0-login-form" novalidate>
      <label for="dp0-login-name">YOUR NAME</label>
      <input id="dp0-login-name" type="text" autocomplete="username" autocapitalize="off" autocorrect="off" spellcheck="false" />
      <label for="dp0-login-pass">PASSWORD</label>
      <input id="dp0-login-pass" type="password" autocomplete="current-password" />
      <p class="bp-error" id="dp0-login-error" role="alert" aria-live="assertive"></p>
      <div class="bp-dialog-actions">
        <button type="submit" class="bp-primary" id="dp0-login-go">SIGN IN</button>
        <button type="button" id="dp0-login-cancel">BACK</button>
      </div>
    </form>
    <p><small>Signing in with a password lasts about fifteen minutes. To stay
    signed in, join this computer to your account instead.</small></p>
    <div class="bp-dialog-actions lz-signin-more">
      <button type="button" id="dp0-pass-go">OPEN A PASS</button>
      <button type="button" id="dp0-activate-go">ACTIVATE WITH A CODE</button>
    </div>
    <h3>Join this computer</h3>
    <p>This computer can join your account as its own device, so it
    stays signed in and can renew itself quietly.</p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-join-go">JOIN THIS COMPUTER</button>
    </div>
    <div id="dp0-join-panel"></div>
  </section>`;
  dp0OpenDialog(overlay);
  const nameBox = overlay.querySelector("#dp0-login-name");
  const passBox = overlay.querySelector("#dp0-login-pass");
  const error = overlay.querySelector("#dp0-login-error");
  const go = overlay.querySelector("#dp0-login-go");
  // Typing is the browser's own job here: no handler runs per keystroke
  // except clearing a stale error once, so letters land instantly.
  const clearError = () => { if (error.textContent) error.textContent = ""; };
  nameBox.addEventListener("input", clearError);
  passBox.addEventListener("input", clearError);
  setTimeout(() => { if (document.body.contains(nameBox)) nameBox.focus({ preventScroll: true }); }, 0);
  overlay.querySelector("#dp0-login-cancel").addEventListener("click", () => dp0CloseDialog());
  overlay.querySelector("#dp0-activate-go").addEventListener("click", () => {
    dp0CloseDialog();
    dp0ActivateDialog({ step: 1 });
  });
  overlay.querySelector("#dp0-pass-go").addEventListener("click", () => {
    dp0CloseDialog();
    dp0PassDialog();
  });
  overlay.querySelector("#dp0-join-go").addEventListener("click", async () => {
    const panel = overlay.querySelector("#dp0-join-panel");
    try {
      const join = await dp0.session.startJoin();
      panel.innerHTML = '<p>On your phone, or another signed-in Macksie, approve this code:</p>' +
        '<p class="lz-join-code"><strong>' +
        escapeHtml(join.userCode) + '</strong></p>' +
        '<p><small>The code waits ten minutes. This computer signs in by itself the moment it is approved.</small></p>' +
        '<div class="bp-dialog-actions"><button type="button" id="dp0-join-stop">STOP WAITING</button></div>';
      let waiting = true;
      panel.querySelector("#dp0-join-stop").addEventListener("click", () => {
        waiting = false;
        dp0.session.cancelJoin();
        panel.innerHTML = "";
      });
      while (waiting) {
        await new Promise((resolve) => setTimeout(resolve, 2500));
        if (!waiting || !document.body.contains(panel)) break;
        const outcome = await dp0.session.pollJoin();
        if (outcome.status === "approved") {
          dp0CloseDialog();
          toast("This computer joined", "It stays signed in on its own key now.", "");
          break;
        }
        if (outcome.status === "denied") { panel.innerHTML = "<p>The join was refused on the other device. Nothing was signed in.</p>"; break; }
        if (outcome.status === "expired") { panel.innerHTML = "<p>The code waited ten minutes and expired. Ask for a new code when you are ready.</p>"; break; }
      }
    } catch (err) {
      error.textContent = plainSignInError(err, "join");
    }
  });
  let busy = false;
  overlay.querySelector("#dp0-login-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    if (busy) return;
    const name = nameBox.value.trim();
    const pass = passBox.value;
    if (!name || !pass) {
      error.textContent = !name ? "Type your name first." : "Type your password too.";
      (!name ? nameBox : passBox).focus();
      return;
    }
    busy = true;
    go.disabled = true;
    go.textContent = "SIGNING IN";
    try {
      const member = await dp0.session.login(name, pass);
      dp0CloseDialog();
      toast("Signed in", `This house is open to ${member.displayName || member.accountName}.`, "");
    } catch (err) {
      error.textContent = plainSignInError(err, "login");
      passBox.select();
    } finally {
      busy = false;
      go.disabled = false;
      go.textContent = "SIGN IN";
    }
  });
}

/** Plain sentences for a sign-in that did not work (lane UI-Overhaul,
 *  2026-12-22). The Core answers a refusal as "Core returned HTTP 401:
 *  {\"error\":\"Name or word not accepted.\"}"; a person must never see
 *  the code or the braces. Status, JSON body, throttle and an unreachable
 *  Core each become one plain sentence. `kind` picks the refusal wording. */
function plainSignInError(err, kind) {
  const raw = String(err && err.message ? err.message : err || "");
  const status = Number((/HTTP (\d{3})/.exec(raw) || [])[1]) || 0;
  let text = raw.replace(/^(Error: )?(Core returned )?HTTP \d{3}:?\s*/, "").trim();
  try {
    const parsed = JSON.parse(text);
    if (parsed && typeof parsed.error === "string") text = parsed.error;
    else if (parsed && typeof parsed.message === "string") text = parsed.message;
    else if (parsed && typeof parsed === "object") text = "";
  } catch { /* not JSON: the words stand as they are */ }
  text = text.replace(/[{}"]/g, "").trim();
  if (status === 429 || /too many/i.test(text)) {
    return "Too many tries in a row. Wait a minute, then try again.";
  }
  if (status === 401 || status === 403 || /not accepted|unauthori[sz]ed|forbidden|wrong password|invalid credentials/i.test(text)) {
    if (kind === "join") return "This computer could not start joining. Sign in with your name and password instead.";
    if (kind === "save") return "That name could not be saved. Try a different name.";
    return "That name and password do not match. Check both and try again.";
  }
  if (status === 409 || /taken|already exists|in use/i.test(text)) return "That name is taken. Pick another one.";
  if (!status && /failed to fetch|networkerror|load failed|no shell|not running|connection|refused|timed? ?out/i.test(raw)) {
    return "Macksie is not answering on this computer right now. Try again in a moment.";
  }
  if (status >= 500) return "Something went wrong on this computer's Macksie. Try again in a moment.";
  if (!text || /[{}<>]|^\w+Error\b/.test(text)) return "Signing in did not work. Try again.";
  return /[.!?]$/.test(text) ? text : `${text}.`;
}

/* ---------------- first activation from a code ---------------- */

/** Plain words for an activation failure. Core's throttle and
 *  policy messages show verbatim; a 401 becomes plain words. */
function dp0ActivationError(err, step) {
  const raw = String(err && err.message ? err.message : err);
  const status = Number((/HTTP (\d{3})/.exec(raw) || [])[1]) || 0;
  let text = raw.replace(/^Core returned HTTP \d+: /, "");
  try {
    const parsed = JSON.parse(text);
    if (parsed && typeof parsed.error === "string") text = parsed.error;
  } catch { /* not JSON: the message stands as it is */ }
  if (status === 429 || /^Too many attempts/i.test(text)) return { kind: "throttle", text };
  if (status === 401 || /not accepted/i.test(text)) {
    return step === 1
      ? { kind: "refused", text: "That name and code don't match. Check the code and try again." }
      : { kind: "ticket", text: "This activation ticket is no longer good. Start over with your name and code." };
  }
  return { kind: "other", text };
}

/** Activation needs this computer's own device key, which only the
 *  desktop shell holds. Outside it the dialog refuses up front so a
 *  one-time code is never spent on a step that cannot finish. */
function dp0CanActivateHere() {
  return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__?.invoke);
}

function dp0ActivateDialog(opts) {
  const step = opts && opts.step === 2 ? 2 : 1;
  const overlay = document.createElement("div");
  overlay.className = "bp-dialog-overlay";
  overlay.dataset.dialogKind = "activate";
  const name = (opts && opts.accountName) || "";
  overlay.innerHTML = step === 1
    ? `<section class="bp-dialog" role="dialog" aria-modal="true" aria-label="Activate with a code">
    <h2>Activate with a code</h2>
    <p>Your name and the one-time code you were given. The code is used up the moment it is accepted.</p>
    <label for="dp0-act-name">NAME</label>
    <input id="dp0-act-name" type="text" autocomplete="username" autocapitalize="off" spellcheck="false" />
    <small class="bp-field-hint">The name the code was made for.</small>
    <label for="dp0-act-code">CODE</label>
    <input id="dp0-act-code" type="text" autocomplete="off" autocapitalize="off" spellcheck="false" />
    <small class="bp-field-hint">The short code (XXXX-XXXX), or the whole long code. Capitals and the dash do not matter.</small>
    <p class="bp-error" id="dp0-act-error" role="alert"></p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-act-next">CONTINUE</button>
      <button type="button" id="dp0-act-back">BACK TO SIGN IN</button>
    </div>
  </section>`
    : `<section class="bp-dialog" role="dialog" aria-modal="true" aria-label="Finish activating">
    <h2>Finish activating ${escapeHtml(name)}</h2>
    <p>The code was accepted. Choose your word and a backup email within fifteen minutes.</p>
    <label for="dp0-act-pass">PASSWORD</label>
    <input id="dp0-act-pass" type="password" autocomplete="new-password" />
    <small class="bp-field-hint">At least 12 characters. Use words that are hard to guess.</small>
    <label for="dp0-act-email">BACKUP EMAIL</label>
    <input id="dp0-act-email" type="email" autocomplete="email" spellcheck="false" />
    <small class="bp-field-hint">Where a way back in can be sent if you ever lose your word.</small>
    <label for="dp0-act-claim">Sealed note (optional), only if you were given one</label>
    <input id="dp0-act-claim" type="text" autocomplete="off" autocapitalize="off" spellcheck="false" />
    <small class="bp-field-hint">Only if another house gave you a sealed note to bring with you. Otherwise leave it empty.</small>
    <p class="bp-error" id="dp0-act-error" role="alert"></p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-act-finish">ACTIVATE</button>
      <button type="button" id="dp0-act-restart">START OVER</button>
    </div>
  </section>`;
  dp0OpenDialog(overlay);
  const error = overlay.querySelector("#dp0-act-error");
  const show = (text) => { error.textContent = text; };
  if (opts && opts.notice) show(opts.notice);
  if (!dp0CanActivateHere()) {
    show("Activation only works in the Macksie desktop app, which holds this computer's own key. Open the desktop app to activate.");
    const primary = overlay.querySelector(step === 1 ? "#dp0-act-next" : "#dp0-act-finish");
    if (primary) primary.disabled = true;
  }
  if (step === 1) {
    overlay.querySelector("#dp0-act-back").addEventListener("click", () => {
      dp0CloseDialog();
      dp0SignInDialog();
    });
    overlay.querySelector("#dp0-act-next").addEventListener("click", async () => {
      const username = overlay.querySelector("#dp0-act-name").value;
      const code = overlay.querySelector("#dp0-act-code").value;
      if (!dp0CanActivateHere()) return;
      if (!username.trim() || !code.trim()) { show("Write your name and paste your code first: a box is empty."); return; }
      try {
        const begun = await dp0.session.beginActivation(username, code);
        dp0CloseDialog();
        dp0ActivateDialog({ step: 2, accountName: begun.accountName });
      } catch (err) {
        show(dp0ActivationError(err, 1).text);
      }
    });
    return;
  }
  const startOver = (notice) => {
    dp0.session.cancelActivation();
    dp0CloseDialog();
    dp0ActivateDialog({ step: 1, notice });
  };
  overlay.querySelector("#dp0-act-restart").addEventListener("click", () => startOver(""));
  overlay.querySelector("#dp0-act-finish").addEventListener("click", async () => {
    const password = overlay.querySelector("#dp0-act-pass").value;
    const backupEmail = overlay.querySelector("#dp0-act-email").value;
    const claim = overlay.querySelector("#dp0-act-claim").value;
    if (!dp0CanActivateHere()) return;
    if (!dp0.session.activationTicketLeftMs()) {
      startOver("That ticket lasted fifteen minutes and has run out. Start over with your name and a new code.");
      return;
    }
    if (password.length < 12) { show("Your password needs at least 12 characters."); return; }
    if (!backupEmail.trim()) { show("Write a backup email first: the box is empty."); return; }
    try {
      const member = await dp0.session.completeActivation({ password, backupEmail, claim });
      dp0CloseDialog();
      toast("Activated", `This house is open to ${member.displayName || member.accountName}.`, "");
    } catch (err) {
      const failure = dp0ActivationError(err, 2);
      if (failure.kind === "ticket") {
        // The ticket is gone for good: retrying cannot help.
        startOver(failure.text);
        return;
      }
      // Anything else: the ticket still lives, so step 2 can be retried.
      show(failure.text);
    }
  });
}

function dp0AccountDialog(member) {
  if (member.troll) { dp0SaveDialog(); return; }
  const overlay = document.createElement("div");
  overlay.className = "bp-dialog-overlay";
  overlay.innerHTML = `<section class="bp-dialog" role="dialog" aria-modal="true" aria-label="Member">
    <h2>${escapeHtml(member.displayName || member.accountName)}</h2>
    <p>You are signed in to this house as its member. Signing out kills
    this session's whole family at the Core, on every device it rides.</p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-logout-go">SIGN OUT</button>
      <button type="button" id="dp0-account-back">BACK</button>
    </div>
    <div id="dp0-devices-panel"></div>
  </section>`;
  dp0OpenDialog(overlay);
  dp0RenderPendingJoins(overlay, member);
  overlay.querySelector("#dp0-account-back").addEventListener("click", () => dp0CloseDialog());
  overlay.querySelector("#dp0-logout-go").addEventListener("click", async () => {
    await dp0.session.logout();
    dp0CloseDialog();
    toast("Signed out", "The house is a skeleton again until a member signs in.", "");
    dp0.session.enterTroll?.();
  });
}


/* The approve surface: when this computer is itself a joined
 * device, it can grant or refuse other devices waiting to join.
 * One plain sentence says what this list is. */
async function dp0RenderPendingJoins(overlay, member) {
  const panel = overlay.querySelector("#dp0-devices-panel");
  if (!panel || !dp0.session || !dp0.session.isJoinedDevice()) return;
  let pending;
  try {
    pending = await dp0.session.pendingJoins();
  } catch {
    return;
  }
  if (!pending.length) {
    panel.innerHTML = "<h3>Devices waiting to join</h3><p>No device is waiting to join your account right now.</p>";
    return;
  }
  panel.innerHTML = "<h3>Devices waiting to join</h3><p>These devices asked to join your account. Approve only a code you are looking at on your own new device.</p>";
  for (const join of pending) {
    const row = document.createElement("div");
    row.className = "bp-dialog-actions";
    const label = document.createElement("span");
    label.textContent = join.name + " (" + join.class + "): code " + join.user_code;
    const approve = document.createElement("button");
    approve.type = "button";
    approve.className = "bp-primary";
    approve.textContent = "APPROVE";
    approve.addEventListener("click", async () => {
      try {
        await dp0.session.approveJoin(join);
        toast("Device joined", join.name + " is signed in as your device now.", "");
        dp0RenderPendingJoins(overlay, member);
      } catch (err) {
        toast("The join was not granted", String(err && err.message ? err.message : err), "");
      }
    });
    const deny = document.createElement("button");
    deny.type = "button";
    deny.textContent = "DENY";
    deny.addEventListener("click", async () => {
      try {
        await dp0.session.denyJoin(join);
        dp0RenderPendingJoins(overlay, member);
      } catch (err) {
        toast("The refusal did not land", String(err && err.message ? err.message : err), "");
      }
    });
    row.append(label, approve, deny);
    panel.appendChild(row);
  }
}

/* ---------------- the troll: save the account ---------------- */

/** A name and a password. Nothing else is asked. */
function dp0SaveDialog() {
  const overlay = document.createElement("div");
  overlay.className = "bp-dialog-overlay";
  overlay.innerHTML = `<section class="bp-dialog" role="dialog" aria-modal="true" aria-label="Save your account">
    <h2>Save your account</h2>
    <p>Everybody here is a troll unless they sit at the Round Table. Saving gives you a name and keeps your things under it. It does not change your rank, and nothing else is needed: no invite, no pass file. Everything you made stays.</p>
    <label for="dp0-save-name">NAME</label>
    <input id="dp0-save-name" type="text" autocomplete="username" autocapitalize="off" spellcheck="false" maxlength="24" />
    <small class="bp-field-hint">2 to 24 letters or numbers, no spaces.</small>
    <label for="dp0-save-pass">PASSWORD</label>
    <input id="dp0-save-pass" type="password" autocomplete="new-password" />
    <small class="bp-field-hint">At least 12 characters. No email is kept, so it cannot be reset. Write it down.</small>
    <p class="bp-error" id="dp0-save-error" role="alert"></p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-save-go">SAVE MY ACCOUNT</button>
      <button type="button" id="dp0-save-signin">I HAVE AN ACCOUNT</button>
      <button type="button" id="dp0-save-pass-open">I HAVE A PASS FILE</button>
      <button type="button" id="dp0-save-later">NOT NOW</button>
    </div>
  </section>`;
  dp0OpenDialog(overlay);
  const error = overlay.querySelector("#dp0-save-error");
  overlay.querySelector("#dp0-save-later").addEventListener("click", () => dp0CloseDialog());
  overlay.querySelector("#dp0-save-signin").addEventListener("click", () => { dp0CloseDialog(); dp0SignInDialog(); });
  overlay.querySelector("#dp0-save-pass-open").addEventListener("click", () => { dp0CloseDialog(); dp0PassDialog(); });
  overlay.querySelector("#dp0-save-go").addEventListener("click", async () => {
    const name = overlay.querySelector("#dp0-save-name").value;
    const password = overlay.querySelector("#dp0-save-pass").value;
    if (!name.trim()) { error.textContent = "Pick a name first. The box is empty."; return; }
    if (password.length < 12) { error.textContent = "Your password needs at least 12 characters."; return; }
    try {
      const member = await dp0.session.saveTroll({ name, password });
      dp0CloseDialog();
      toast("Saved", `You are ${member.displayName || member.accountName}. Everything is still here.`, "");
    } catch (err) {
      error.textContent = plainSignInError(err, "save");
    }
  });
}

/* ---------------- a pass: a file or link the app opens ---------------- */

function dp0PassDialog() {
  const overlay = document.createElement("div");
  overlay.className = "bp-dialog-overlay";
  overlay.innerHTML = `<section class="bp-dialog" role="dialog" aria-modal="true" aria-label="Open a pass">
    <h2>Open a pass</h2>
    <p>A pass is the file or link someone gave you. It works once. You can also drop the file onto this window.</p>
    <label for="dp0-pass-file">PASS FILE</label>
    <input id="dp0-pass-file" type="file" accept=".macksie-pass" />
    <label for="dp0-pass-link">OR PASTE THE PASS LINK</label>
    <input id="dp0-pass-link" type="password" autocomplete="off" spellcheck="false" />
    <p class="bp-error" id="dp0-pass-error" role="alert"></p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-pass-next">CONTINUE</button>
      <button type="button" id="dp0-pass-code">TYPE A CODE INSTEAD</button>
      <button type="button" id="dp0-pass-back">BACK</button>
    </div>
  </section>`;
  dp0OpenDialog(overlay);
  const error = overlay.querySelector("#dp0-pass-error");
  overlay.querySelector("#dp0-pass-back").addEventListener("click", () => dp0CloseDialog());
  overlay.querySelector("#dp0-pass-code").addEventListener("click", () => { dp0CloseDialog(); dp0ActivateDialog({ step: 1 }); });
  overlay.querySelector("#dp0-pass-file").addEventListener("change", async (event) => {
    const file = event.target.files && event.target.files[0];
    if (file) dp0OfferPass(await dp0ReadPassFile(file), error);
  });
  overlay.querySelector("#dp0-pass-next").addEventListener("click", () => {
    dp0OfferPass(overlay.querySelector("#dp0-pass-link").value, error);
  });
}

/** A file too big to be a pass is not read at all. */
async function dp0ReadPassFile(file) {
  return file.size <= window.MacksiePass.PASS_MAX_BYTES ? file.text() : "";
}

/** Read what was given and, if it is a pass, ask before opening
 *  it: opening spends it. */
function dp0OfferPass(text, errorSlot) {
  let pass;
  try {
    pass = window.MacksiePass.parsePass(text);
  } catch (err) {
    if (errorSlot) errorSlot.textContent = err.message;
    else toast("Pass not opened", err.message, "");
    return;
  }
  if (errorSlot) dp0CloseDialog();
  const member = dp0.session && dp0.session.member();
  const overlay = document.createElement("div");
  overlay.className = "bp-dialog-overlay";
  overlay.innerHTML = `<section class="bp-dialog" role="dialog" aria-modal="true" aria-label="Open this pass">
    <h2>Open a pass for ${escapeHtml(pass.seat)}?</h2>
    <p>Next you choose a password and a backup email.</p>
    ${member && member.troll ? "<p>What you made as a troll stays with the troll on this computer. It does not move to this account.</p>" : ""}
    <p class="bp-error" id="dp0-offer-error" role="alert"></p>
    <div class="bp-dialog-actions">
      <button type="button" class="bp-primary" id="dp0-offer-open">OPEN</button>
      <button type="button" id="dp0-offer-cancel">CANCEL</button>
    </div>
  </section>`;
  dp0OpenDialog(overlay);
  const error = overlay.querySelector("#dp0-offer-error");
  if (!dp0CanActivateHere()) {
    error.textContent = "A pass only opens in the Macksie desktop app, which holds this computer's own key.";
    overlay.querySelector("#dp0-offer-open").disabled = true;
  }
  overlay.querySelector("#dp0-offer-cancel").addEventListener("click", () => dp0CloseDialog());
  overlay.querySelector("#dp0-offer-open").addEventListener("click", async () => {
    if (!dp0CanActivateHere()) return;
    try {
      const begun = await dp0.session.beginActivation(pass.seat, pass.secret);
      dp0CloseDialog();
      dp0ActivateDialog({ step: 2, accountName: begun.accountName });
    } catch (err) {
      const failure = dp0ActivationError(err, 1);
      error.textContent = failure.kind === "refused"
        ? "This pass has been used, taken back, or replaced. Ask for a new one."
        : failure.text;
    }
  });
}

/** A pass dropped on the window, or handed to the app when it
 *  started (the file was opened with Macksie). */
function dp0ListenForPasses() {
  if (!window.MacksiePass) return;
  document.addEventListener("dragover", (event) => {
    if (event.dataTransfer?.types?.includes("Files")) event.preventDefault();
  });
  document.addEventListener("drop", async (event) => {
    const file = event.dataTransfer?.files?.[0];
    if (!file) return;
    event.preventDefault();
    if (!file.name.endsWith(".macksie-pass")) return;
    dp0OfferPass(await dp0ReadPassFile(file), null);
  });
  Promise.resolve(dp0Invoke("opened_pass"))
    .then((text) => { if (text) dp0OfferPass(text, null); })
    .catch(() => {});
}

/** Said once, the first time this computer walks in as a troll. */
function dp0TellTroll(member) {
  if (!member || !member.troll) return;
  try {
    if (window.localStorage.getItem("macksie-troll-told")) return;
    window.localStorage.setItem("macksie-troll-told", "1");
  } catch { return; }
  toast("You are a troll here", "Everybody is, unless they sit at the Round Table. Save a name and a password any time to keep your things.", "");
}

/* ---------------- engine boot ---------------- */

function dp0Init() {
  if (!window.MacksieFocus || dp0.engine) return;
  dp0.engine = window.MacksieFocus.createFocusEngine({
    onFocus: (item) => dp0ApplyFocus(item),
    onActivate: (item) => {
      if (!item || !item.el) return;
      if (item.oskKey !== undefined && dp0.osk) { dp0PressOskKey(item); return; }
      const tag = item.el.tagName;
      if ((tag === "INPUT" || tag === "TEXTAREA") && item.el.type !== "checkbox" && item.el.type !== "radio") {
        dp0OpenKeyboard(item.el);
        return;
      }
      item.el.click();
    },
    onBack: () => {
      if (wardDrawerOpen()) { setWardDrawer(false); return; }
      const route = currentPage();
      if (route.startsWith("games/game/")) {
        const entryId = decodeURIComponent(route.slice("games/game/".length));
        window.location.hash = `#/games/shelf/${encodeURIComponent(entryId.split("/")[0])}`;
      } else if (route === "games/kart" || route === "games/arena" || route === "games/board" || route === "games/night" || route.startsWith("games/shelf/")) {
        window.location.hash = "#/games";
      } else if (route !== "home") window.location.hash = "#/";
    },
  });
  dp0.poller = window.MacksieFocus.createGamepadPoller(dp0.engine, null);
  dp0.poller.start();
  window.addEventListener("gamepadconnected", () => document.body.classList.add("pad-seen"));
  window.addEventListener("gamepadconnected", () => toast("Controller", "A gamepad is driving the shell. D-pad moves, A opens, B goes back.", ""));

  // Keyboard parity, capture phase: arrows always drive the engine
  // (a focused field still gets its letters; the OSK serves the pad).
  document.addEventListener("keydown", (event) => {
    dp0.pointing = false;
    if (event.key === "Tab") dp0.tabbing = true; // Round 14 — the focus this key moves is marked (see focusin below)
    const action = window.MacksieFocus.keyToAction(event.key);
    if (!action) return;
    const tag = document.activeElement?.tagName || "";
    const typing = (tag === "TEXTAREA") || (tag === "INPUT" && !["checkbox", "radio", "button"].includes(document.activeElement.type));
    if (action === "back" && (dp0.osk || dp0.dialog)) {
      event.preventDefault(); event.stopPropagation();
      dp0.engine.back();
      return;
    }
    if (typing && action !== "back") return;
    if (["up", "down", "left", "right"].includes(action)) {
      event.preventDefault();
      dp0.engine.move(action);
    }
  }, true);

  // Round 14 — Tab- and mouse-driven focus mark the focused control bp-focused at once,
  // the same marker the pad/arrow path sets (and keeps the engine's current
  // control in step, so arrows carry on from where Tab landed). Script and
  // timer focus are untouched; focus on something the engine does not
  // list clears the marker rather than leaving it on the control Tab left.
  document.addEventListener("keyup", (event) => { if (event.key === "Tab") dp0.tabbing = false; }, true);
  // A mouse press does the same: the click focuses the control (mousedown's default
  // action, after this capture handler), focusin marks it, and a press that lands
  // on nothing focusable clears the marker the focus just left.
  document.addEventListener("mousedown", () => { dp0.tabbing = false; dp0.pointing = true; }, true);
  document.addEventListener("mouseup", () => {
    dp0.pointing = false;
    if (dp0.focusedEl && !dp0.dialog && !dp0.osk && document.activeElement !== dp0.focusedEl) dp0ApplyFocus(null);
  }, true);
  window.addEventListener("blur", () => { dp0.tabbing = false; dp0.pointing = false; });
  document.addEventListener("focusin", (event) => dp0InputFocus(event.target), true);

  // Any text field can summon the keyboard with a click too — the pad
  // is never required, and neither is a physical keyboard. (On the
  // desktop shell the gate in dp0OpenKeyboard refuses every summon:
  // the keyboard is a TV / touchscreen surface only.)
  document.addEventListener("click", (event) => {
    const field = event.target.closest ? event.target.closest("input[type='text'], input[type='search'], input:not([type]), textarea") : null;
    if (field && !dp0.osk && event.detail !== 0) dp0OpenKeyboard(field);
  });

  // The Crown's member chip.
  document.getElementById("crown-member")?.addEventListener("click", () => {
    const member = dp0.session ? dp0.session.member() : null;
    if (member) dp0AccountDialog(member);
    else dp0SignInDialog();
  });

  // The member session over the Core's accounts door. Tokens ride the
  // platform Secret Service through the Rust bridge; the access token
  // itself never leaves memory.
  // The rooms framed inside the shell (same origin) ask for the
  // member's session here when a road needs the member, not the house.
  window.macksieMemberToken = () => {
    try { return dp0.session ? dp0.session.accessToken() : null; } catch { return null; }
  };
  // Tavern's "Message in Talk": private messages stay in Talk, so a framed
  // room hands the member's name here and Talk opens on that thread.
  window.macksieOpenTalk = (member) => {
    const name = String(member || "").trim();
    if (name) { talkState.selected = name; talkState.draftTo = name; }
    window.location.hash = "#/talk";
  };
  if (window.MacksieSession) {
    dp0.session = window.MacksieSession.createSession({
      request: dp0SessionRequest,
      secretStore: (name, value) => dp0Invoke("secret_store", { name, value }) ?? Promise.reject(new Error("no shell")),
      secretLookup: (name) => dp0Invoke("secret_lookup", { name }) ?? Promise.resolve(null),
      secretClear: (name) => dp0Invoke("secret_clear", { name }) ?? Promise.resolve(),
      devicePublicKey: () => dp0Invoke("device_key_public") ?? Promise.reject(new Error("This computer cannot hold a device key here, so it cannot join. Sign in with your name and word instead.")),
      deviceSignNonce: (nonce) => dp0Invoke("device_sign_nonce", { nonce }) ?? Promise.reject(new Error("no shell")),
      deviceSignJoin: (grant) => dp0Invoke("device_sign_join", { joinId: grant.joinId, devicePubkey: grant.devicePubkey, userCode: grant.userCode }) ?? Promise.reject(new Error("no shell")),
      deviceName: () => dp0Invoke("device_name") ?? Promise.resolve(null),
      onChange: (member) => { dp0UpdateCrown(member); dp0ReopenLockedRooms(member); },
    });
    dp0.session.restore()
      .then((member) => member || dp0.session.enterTroll())
      .then(dp0TellTroll);
    dp0ListenForPasses();
  }

  dp0AfterRender(currentPage());
  // The smoke driver and tests reach the layer through here.
  window.MacksieDP0 = {
    openSignIn: () => dp0SignInDialog(),
    dialog: () => dp0.dialog,
    closeDialog: () => dp0CloseDialog(),
    engine: () => dp0.engine,
    poller: () => dp0.poller,
    session: () => dp0.session,
    osk: () => dp0.osk,
    collect: () => dp0Collect(),
    openKeyboard: (el) => dp0OpenKeyboard(el),
  };
}

/* SENTRY-FACE-BEGIN */
/* ------------------------------------------------------------------ *
 *  Sentry — your cameras (space 27). Off until you turn them on.
 *  The decisions live in sentry.js (SentryLib), pinned by
 *  tests/sentry.test.js; this section paints them. Every road is a
 *  relative /api/v1/sentry path on this computer's own Core: there is
 *  no outside address anywhere in the face.
 * ------------------------------------------------------------------ */

const sentryUi = {
  note: "", noteTone: "", error: null, loaded: false, cameras: [], removing: null,
  add: { step: "pick", found: null, searching: false, form: { name: "", address: "", username: "", password: "", rtsp_url: "", sub_url: "" }, tested: null, busy: false },
  clips: null, archives: [], viewing: null, playUrl: null, liveUrl: null, liveNote: "", picTimer: null, posterUrls: {},
};

const sentry = window.SentryLib ? window.SentryLib.createSentry({
  call: (method, path, body) => {
    if (!dp0.session || !dp0.session.member()) return Promise.reject(new Error(SIGNED_OUT_SENTENCE));
    return dp0.session.authedRequest(method, path, body);
  },
  blob: async (path) => {
    if (!dp0.session || !dp0.session.member()) throw new Error(SIGNED_OUT_SENTENCE);
    await dp0.session.ensureFresh();
    const response = await fetch(`${CORE_BASE}${path}`, { headers: { Authorization: `Bearer ${dp0.session.accessToken()}` } });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return response.blob();
  },
  objectUrl: (b) => URL.createObjectURL(b),
  revoke: (url) => { if (url) URL.revokeObjectURL(url); },
}) : null;

function sentryRoute() {
  const rest = currentPage().startsWith("sentry/") ? currentPage().slice(7) : "";
  if (rest === "add") return { view: "add" };
  if (rest === "removed") return { view: "removed" };
  if (rest.startsWith("removed/")) return { view: "archive", id: rest.slice(8) };
  return rest ? { view: "camera", id: rest } : { view: "home" };
}

/** The pip: in the page chrome, on every route. Shown only while some
 *  camera's watching is on. */
async function sentryPipTick() {
  const pip = document.getElementById("sentry-pip");
  if (!pip || !sentry || !dp0.session || !dp0.session.member()) { if (pip) pip.hidden = true; return; }
  try {
    const model = await sentry.loadStatus();
    pip.hidden = !model.visible;
    pip.textContent = model.text;
    pip.setAttribute("href", model.href);
    pip.setAttribute("aria-label", `${model.text}. Open Sentry.`);
  } catch (error) { pip.hidden = true; }
}

function sentryLeave() {
  if (sentryUi.picTimer) { clearInterval(sentryUi.picTimer); sentryUi.picTimer = null; }
}

function sentryPaint() {
  if (!(currentPage() === "sentry" || currentPage().startsWith("sentry/"))) return;
  const el = document.getElementById("page");
  if (!el) return;
  el.innerHTML = renderSentryFace();
  bindSentryFace();
  dp0AfterRender("sentry");
}

function sentryWarn(error) {
  sentryUi.note = window.SentryLib.cleanError(error);
  sentryUi.noteTone = "warn";
}

async function loadSentryFace() {
  if (!sentry) return;
  const route = sentryRoute();
  try {
    await sentry.loadCameras();
    sentryUi.cameras = sentry.state.cameras;
    if (route.view === "removed") sentryUi.archives = (await dp0.session.authedRequest("GET", window.SentryLib.SENTRY_ROADS.archives, null)).archives || [];
    if (route.view === "camera" || route.view === "archive") sentryUi.clips = await sentry.loadClips(route.id).catch(() => null);
    sentryUi.error = null;
  } catch (error) {
    sentryUi.error = playCleanError(error);
  }
  sentryUi.loaded = true;
  const typing = document.activeElement && /^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName) && document.activeElement.closest("#page");
  if (!typing) sentryPaint();
  sentryStartPictures();
}

/** Pictures only for live cameras, only while this face is on screen. */
function sentryStartPictures() {
  sentryLeave();
  const tick = async () => {
    if (!(currentPage() === "sentry" || currentPage().startsWith("sentry/"))) return sentryLeave();
    await sentry.refreshPictures(!document.hidden);
    document.querySelectorAll("img[data-sentry-pic]").forEach((img) => {
      const url = sentry.state.pictures[img.getAttribute("data-sentry-pic")];
      if (url && img.getAttribute("src") !== url) img.setAttribute("src", url);
    });
  };
  tick();
  sentryUi.picTimer = setInterval(tick, 1500);
}

function sentryTileHtml(camera) {
  const S = window.SentryLib;
  const t = S.tileModel(camera);
  const picture = t.wantsPicture
    ? `<img class="sentry-pic" data-sentry-pic="${escapeHtml(t.id)}" alt="Live picture from ${escapeHtml(t.name)}" />`
    : `<div class="sentry-pic sentry-off" aria-hidden="true">${t.on ? escapeHtml(t.word) : "Off, nothing is being watched"}</div>`;
  return `<div class="item sentry-tile${t.on ? " on" : ""}">
    <a href="#/sentry/${escapeHtml(t.id)}" class="sentry-tile-link">${picture}</a>
    <div class="item-title">${escapeHtml(t.name)} <span class="badge sentry-state sentry-${t.on ? "watching" : "off"}">${escapeHtml(t.word)}</span>${t.recording ? ` <span class="badge sentry-rec">Saving a clip</span>` : ""}</div>
    ${t.problem ? `<div class="item-meta">${escapeHtml(t.problem)}</div>` : ""}
    <div class="item-actions"><button class="btn tally-big sentry-switch${t.on ? " on" : ""}" data-sentry-watch="${escapeHtml(t.id)}" data-on="${t.on ? "1" : "0"}" aria-pressed="${t.on ? "true" : "false"}">${escapeHtml(t.switchWords)}</button> <a class="btn" href="#/sentry/${escapeHtml(t.id)}">Open</a></div>
  </div>`;
}

function sentryAddHtml() {
  const S = window.SentryLib;
  const a = sentryUi.add;
  const f = a.form;
  const field = (id, label, value, type, hint) => `<label class="field"><span>${label}</span><input type="${type || "text"}" id="${id}" value="${escapeHtml(value)}" autocomplete="off" />${hint ? `<small class="hint">${hint}</small>` : ""}</label>`;
  const found = a.found
    ? (a.found.length
      ? `<div class="item-list">${a.found.map((c, i) => `<button class="item sentry-found" data-sentry-found="${i}"><span class="item-title">${escapeHtml(c.name || "A camera")}</span> <span class="item-meta">${escapeHtml(c.hardware || "")} ${escapeHtml(c.address)}</span></button>`).join("")}</div>`
      : emptyHintHtml("No cameras answered. Some networks hide them: type its address below instead."))
    : "";
  const tested = a.tested
    ? `<div class="item sentry-tested"><img class="sentry-pic" alt="What the camera shows" src="data:image/jpeg;base64,${a.tested.snapshot_jpeg_base64}" />
        <div class="item-meta">Found it${a.tested.via === "onvif" ? " (it told us its own stream addresses)" : ""}${a.tested.ptz ? " · it can turn and tilt (not controlled yet)" : ""}.</div></div>` : "";
  return `<p><a href="#/sentry">← Sentry</a></p><h2 class="section-title">Add a camera</h2>
    <p class="hint">Adding a camera does not start watching. It will appear switched off, and only you can turn it on.</p>
    <div class="item"><div class="item-actions"><button class="btn tally-big" id="sentry-find">${a.searching ? "Looking…" : "Find cameras on my network"}</button></div>${found}</div>
    ${field("sentry-address", "Or type its address", f.address, "text", "For example 192.168.1.60: a camera must be on your own network.")}
    ${field("sentry-user", "The camera's own name", f.username, "text", "The one you set in the camera's own app.")}
    ${field("sentry-pass", "The camera's own word (password)", f.password, "password")}
    <div class="item-actions"><button class="btn" id="sentry-test">${a.busy ? "Checking…" : "Test it: show me what it sees"}</button></div>
    ${tested}
    <details><summary>Advanced: the stream addresses</summary>
      ${field("sentry-rtsp", "Main picture address", f.rtsp_url || (a.tested ? a.tested.rtsp_url : ""), "text")}
      ${field("sentry-sub", "Small picture address (optional)", f.sub_url || (a.tested && a.tested.sub_url ? a.tested.sub_url : ""), "text")}
    </details>
    ${field("sentry-name", "Name it", f.name, "text", "For example Hall, or Kitchen.")}
    <div class="item-actions"><button class="btn tally-big" id="sentry-add-send">Add this camera (it will be off)</button> <a class="btn" href="#/sentry">Cancel</a></div>`;
}

function sentryRemoveHtml(camera) {
  const S = window.SentryLib;
  return `<div class="item sentry-remove" role="alertdialog" aria-label="Remove ${escapeHtml(camera.name)}">
    <h2 class="section-title">Remove ${escapeHtml(camera.name)}</h2>
    <p>${escapeHtml(S.REMOVE_QUESTION)}</p>
    ${S.REMOVE_CHOICES.map((c) => `<div class="item-actions"><button class="btn tally-big" data-sentry-remove-choice="${c.id}">${escapeHtml(c.words)}</button> <span class="item-meta">${escapeHtml(c.detail)}</span></div>`).join("")}
    <div class="item-actions"><button class="btn" id="sentry-remove-cancel">Cancel: keep the camera</button></div>
  </div>`;
}

function sentryClipsHtml(camera) {
  const S = window.SentryLib;
  const clips = sentryUi.clips;
  if (!clips) return emptyHintHtml("No clips yet.");
  const disk = clips.disk && clips.disk.warning ? `<div class="form-note warn" role="status">${escapeHtml(clips.disk.warning)}</div>` : "";
  const rows = (clips.clips || []).map((c) => {
    const w = S.clipWords(c);
    return `<div class="item sentry-clip">
      ${c.has_poster ? `<img class="sentry-poster" data-sentry-poster="${escapeHtml(c.id)}" alt="" />` : ""}
      <div class="item-title">${escapeHtml(w.title)}</div><div class="item-meta">${escapeHtml(w.meta)}</div>
      <div class="item-actions"><button class="btn" data-sentry-play="${escapeHtml(c.id)}">Play</button>
        <button class="btn${c.pinned ? " on" : ""}" data-sentry-pin="${escapeHtml(c.id)}" data-on="${c.pinned ? "1" : "0"}" aria-pressed="${c.pinned ? "true" : "false"}">${c.pinned ? "★ Pinned" : "☆ Pin"}</button>
        <button class="btn" data-sentry-delclip="${escapeHtml(c.id)}">Delete</button></div></div>`;
  });
  return `${disk}${rows.length ? `<div class="item-list">${rows.join("")}</div>` : emptyHintHtml("No clips yet. Sentry saves one only when something moves.")}
    ${sentryUi.playUrl ? `<video class="sentry-player" controls autoplay src="${escapeHtml(sentryUi.playUrl)}"></video>` : ""}`;
}

function sentrySingleHtml(camera) {
  const S = window.SentryLib;
  const t = S.tileModel(camera);
  const live = t.wantsPicture
    ? `<img class="sentry-pic sentry-big" data-sentry-pic="${escapeHtml(t.id)}" alt="Live picture from ${escapeHtml(t.name)}" />
       <div class="item-actions"><button class="btn" id="sentry-livevideo">Watch live video</button> <button class="btn" id="sentry-savelast">Save the last 30 seconds</button></div>
       ${sentryUi.liveUrl ? `<video class="sentry-player" controls autoplay muted src="${escapeHtml(sentryUi.liveUrl)}"></video>` : ""}
       ${sentryUi.liveNote ? `<p class="hint">${escapeHtml(sentryUi.liveNote)}</p>` : ""}`
    : `<div class="sentry-pic sentry-off sentry-big">${t.on ? escapeHtml(t.word) : "Off, nothing is being watched. Turning it on is your choice alone."}</div>`;
  const sens = S.SENSITIVITY_WORDS.map(([n, words]) => `<option value="${n}"${camera.sensitivity === n ? " selected" : ""}>${escapeHtml(words)}</option>`).join("");
  const chosen = S.retentionChoiceFor(camera.retention);
  const ret = S.RETENTION_CHOICES.map((c) => `<option value="${c.id}"${c.id === chosen ? " selected" : ""}>${escapeHtml(c.words)}</option>`).join("");
  return `<p><a href="#/sentry">← Sentry</a></p>
    <h2 class="section-title">${escapeHtml(t.name)} <span class="badge sentry-state sentry-${t.on ? "watching" : "off"}">${escapeHtml(t.word)}</span></h2>
    ${t.problem ? `<div class="form-note warn" role="status">${escapeHtml(t.problem)}</div>` : ""}
    ${live}
    <div class="item-actions"><button class="btn tally-big sentry-switch${t.on ? " on" : ""}" data-sentry-watch="${escapeHtml(t.id)}" data-on="${t.on ? "1" : "0"}" aria-pressed="${t.on ? "true" : "false"}">${escapeHtml(t.switchWords)}</button></div>
    <h2 class="section-title">Saved clips</h2>${sentryClipsHtml(camera)}
    <details><summary>This camera's settings</summary>
      <label class="tally-tick"><input type="checkbox" id="sentry-audio"${camera.audio ? " checked" : ""} /> Record sound too (off unless you turn it on)</label>
      <label class="field"><span>How easily movement counts</span><select id="sentry-sens">${sens}</select></label>
      <label class="field"><span>Old clips</span><select id="sentry-ret">${ret}</select><small class="hint">${escapeHtml(S.RETENTION_PINNED_WORDS)}</small></label>
      <div class="item-actions"><button class="btn" id="sentry-remove">Remove this camera…</button></div>
    </details>
    ${sentryUi.removing === camera.id ? sentryRemoveHtml(camera) : ""}`;
}

function renderSentryFace() {
  const S = window.SentryLib;
  const head = `<h1 class="page-title">Sentry</h1><p class="page-sub sentry-sentence">${escapeHtml(S.SENTRY_SENTENCE)}</p>`;
  const note = sentryUi.note ? `<div class="form-note ${escapeHtml(sentryUi.noteTone)}" role="status">${escapeHtml(sentryUi.note)}</div>` : "";
  if (sentryUi.error) return `${head}${roomErrorHtml(sentryUi.error)}`;
  const route = sentryRoute();
  if (route.view === "add") return `${head}${note}${sentryAddHtml()}`;
  if (route.view === "removed") {
    const rows = sentryUi.archives.map((a) => `<a class="item" href="#/sentry/removed/${escapeHtml(a.camera_id)}"><span class="item-title">${escapeHtml(a.name)}</span> <span class="item-meta">${a.clips} clips kept</span></a>`).join("");
    return `${head}${note}<p><a href="#/sentry">← Sentry</a></p><h2 class="section-title">Removed cameras: clips you kept</h2>${rows || emptyHintHtml("No clips are being kept for removed cameras.")}`;
  }
  if (route.view === "archive") {
    return `${head}${note}<p><a href="#/sentry/removed">← Removed cameras</a></p><h2 class="section-title">Kept clips</h2>${sentryClipsHtml({ id: route.id })}
      <div class="item-actions"><button class="btn" data-sentry-delarchive="${escapeHtml(route.id)}">Delete all of these clips for good</button></div>`;
  }
  if (route.view === "camera") {
    const camera = sentryUi.cameras.find((c) => c.id === route.id);
    if (!sentryUi.loaded) return `${head}<p class="hint">Sentry is being fetched&hellip;</p>`;
    if (!camera) return `${head}${note}<p><a href="#/sentry">← Sentry</a></p>${emptyHintHtml("No camera by that name stands here.")}`;
    return `${head}${note}${sentrySingleHtml(camera)}`;
  }
  if (!sentryUi.loaded) return `${head}<p class="hint">Sentry is being fetched&hellip;</p>`;
  const tiles = sentryUi.cameras.map(sentryTileHtml).join("");
  return `${head}${note}<p class="hint">${escapeHtml(S.SENTRY_PRIVACY_WORDS)}</p>
    <div class="item-actions"><a class="btn tally-big" href="#/sentry/add">Add a camera</a> <a class="btn" href="#/sentry/removed">Removed cameras</a></div>
    ${tiles ? `<div class="sentry-grid">${tiles}</div>` : emptyHintHtml("No cameras yet. Add one: it will be off until you turn it on.")}`;
}

function bindSentryFace() {
  if (!sentry) return;
  const S = window.SentryLib;
  const $ = (id) => document.getElementById(id);
  const refresh = async (words) => {
    if (words) { sentryUi.note = words; sentryUi.noteTone = "ok"; }
    await sentry.loadCameras().catch(() => {});
    sentryUi.cameras = sentry.state.cameras;
    const route = sentryRoute();
    if (route.view === "camera") sentryUi.clips = await sentry.loadClips(route.id).catch(() => null);
    sentryPaint();
    sentryStartPictures();
    sentryPipTick();
  };
  document.querySelectorAll("[data-sentry-watch]").forEach((b) => b.addEventListener("click", async () => {
    const turningOn = b.getAttribute("data-on") !== "1";
    try {
      await sentry.setWatching(b.getAttribute("data-sentry-watch"), turningOn);
      sentryUi.liveUrl = null;
      await refresh(turningOn ? "Watching is on." : "Watching is off. Nothing is being watched.");
    } catch (error) { sentryWarn(error); sentryPaint(); }
  }));
  // — the add flow
  const readForm = () => {
    const f = sentryUi.add.form;
    const take = (id, key) => { const el = $(id); if (el) f[key] = el.value; };
    take("sentry-address", "address"); take("sentry-user", "username"); take("sentry-pass", "password");
    take("sentry-rtsp", "rtsp_url"); take("sentry-sub", "sub_url"); take("sentry-name", "name");
    return f;
  };
  $("sentry-find")?.addEventListener("click", async () => {
    readForm(); sentryUi.add.searching = true; sentryPaint();
    try { sentryUi.add.found = (await sentry.discover()).found || []; } catch (error) { sentryWarn(error); sentryUi.add.found = []; }
    sentryUi.add.searching = false; sentryPaint();
  });
  document.querySelectorAll("[data-sentry-found]").forEach((b) => b.addEventListener("click", () => {
    const f = readForm(); const c = sentryUi.add.found[Number(b.getAttribute("data-sentry-found"))];
    if (c) { f.address = c.address; if (!f.name) f.name = c.name || ""; }
    sentryPaint();
  }));
  $("sentry-test")?.addEventListener("click", async () => {
    const f = readForm(); sentryUi.add.busy = true; sentryUi.note = ""; sentryPaint();
    try { sentryUi.add.tested = await sentry.testCamera(f); sentryUi.note = "That is the camera. Name it and add it."; sentryUi.noteTone = "ok"; }
    catch (error) { sentryUi.add.tested = null; sentryWarn(error); }
    sentryUi.add.busy = false; sentryPaint();
  });
  $("sentry-add-send")?.addEventListener("click", async () => {
    const f = readForm();
    try {
      const form = { ...f };
      if (sentryUi.add.tested) { form.rtsp_url = form.rtsp_url || sentryUi.add.tested.rtsp_url; form.sub_url = form.sub_url || sentryUi.add.tested.sub_url || ""; form.address = ""; }
      await sentry.addCamera(form);
      sentryUi.add = { step: "pick", found: null, searching: false, form: { name: "", address: "", username: "", password: "", rtsp_url: "", sub_url: "" }, tested: null, busy: false };
      sentryUi.note = S.SENTRY_ADD_OFF_WORDS; sentryUi.noteTone = "ok";
      window.location.hash = "#/sentry"; // ends on an OFF tile
    } catch (error) { sentryWarn(error); sentryPaint(); }
  });
  // — a camera's own page
  $("sentry-audio")?.addEventListener("change", async (e) => {
    const route = sentryRoute();
    try { await sentry.setAudio(route.id, e.target.checked); await refresh(e.target.checked ? "Sound will be recorded." : "Sound is off."); } catch (error) { sentryWarn(error); sentryPaint(); }
  });
  $("sentry-sens")?.addEventListener("change", async (e) => {
    try { await sentry.setMotion(sentryRoute().id, e.target.value, []); await refresh("Saved."); } catch (error) { sentryWarn(error); sentryPaint(); }
  });
  $("sentry-ret")?.addEventListener("change", async (e) => {
    try { await sentry.setRetention(sentryRoute().id, e.target.value); await refresh(e.target.value === "forever" ? "Clips are kept until you delete them." : "Saved. Pinned clips are never deleted."); } catch (error) { sentryWarn(error); sentryPaint(); }
  });
  $("sentry-savelast")?.addEventListener("click", async () => {
    try { await sentry.saveLast(sentryRoute().id); await refresh("Saved the last 30 seconds."); } catch (error) { sentryWarn(error); sentryPaint(); }
  });
  $("sentry-livevideo")?.addEventListener("click", async () => {
    const camera = sentryUi.cameras.find((c) => c.id === sentryRoute().id);
    try {
      const parts = await sentry.liveVideo(camera);
      if (!parts || !parts.length) throw new Error("The camera has not shown a picture yet.");
      if (sentryUi.liveUrl) URL.revokeObjectURL(sentryUi.liveUrl);
      sentryUi.liveUrl = URL.createObjectURL(new Blob(parts, { type: "video/mp2t" }));
      sentryUi.liveNote = "";
    } catch (error) { sentryUi.liveNote = S.SENTRY_NO_VIDEO_WORDS; }
    sentryPaint();
  });
  document.querySelectorAll(".sentry-player").forEach((v) => v.addEventListener("error", () => { sentryUi.liveNote = S.SENTRY_NO_VIDEO_WORDS; sentryUi.liveUrl = null; sentryUi.playUrl = null; sentryPaint(); }, { once: true }));
  // — clips
  const camId = () => { const r = sentryRoute(); return r.id; };
  document.querySelectorAll("[data-sentry-poster]").forEach(async (img) => {
    try {
      const b = await (await fetch(`${CORE_BASE}${S.roadFor.poster(camId(), img.getAttribute("data-sentry-poster"))}`, { headers: { Authorization: `Bearer ${dp0.session.accessToken()}` } })).blob();
      img.setAttribute("src", URL.createObjectURL(b));
    } catch (e) { /* no poster is fine */ }
  });
  document.querySelectorAll("[data-sentry-play]").forEach((b) => b.addEventListener("click", async () => {
    try {
      const clip = await fetch(`${CORE_BASE}${S.roadFor.clip(camId(), b.getAttribute("data-sentry-play"))}`, { headers: { Authorization: `Bearer ${dp0.session.accessToken()}` } });
      if (!clip.ok) throw new Error(`HTTP ${clip.status}`);
      if (sentryUi.playUrl) URL.revokeObjectURL(sentryUi.playUrl);
      sentryUi.playUrl = URL.createObjectURL(await clip.blob());
    } catch (error) { sentryWarn(error); }
    sentryPaint();
  }));
  document.querySelectorAll("[data-sentry-pin]").forEach((b) => b.addEventListener("click", async () => {
    try { await sentry.markClip(camId(), b.getAttribute("data-sentry-pin"), { pinned: b.getAttribute("data-on") !== "1" }); await refresh(); } catch (error) { sentryWarn(error); sentryPaint(); }
  }));
  document.querySelectorAll("[data-sentry-delclip]").forEach((b) => b.addEventListener("click", async () => {
    if (!window.confirm("Delete this clip for good? It cannot be brought back.")) return;
    try { await sentry.deleteClip(camId(), b.getAttribute("data-sentry-delclip")); await refresh("Deleted."); } catch (error) { sentryWarn(error); sentryPaint(); }
  }));
  document.querySelectorAll("[data-sentry-delarchive]").forEach((b) => b.addEventListener("click", async () => {
    if (!window.confirm("Delete every kept clip of this removed camera for good?")) return;
    try { await dp0.session.authedRequest("DELETE", S.roadFor.archive(b.getAttribute("data-sentry-delarchive")), null); window.location.hash = "#/sentry/removed"; } catch (error) { sentryWarn(error); sentryPaint(); }
  }));
  // — remove: the member must choose keep or delete; there is no default
  $("sentry-remove")?.addEventListener("click", () => { sentryUi.removing = sentryRoute().id; sentryPaint(); });
  $("sentry-remove-cancel")?.addEventListener("click", () => { sentryUi.removing = null; sentryPaint(); });
  document.querySelectorAll("[data-sentry-remove-choice]").forEach((b) => b.addEventListener("click", async () => {
    try {
      await sentry.removeCamera(sentryUi.removing, b.getAttribute("data-sentry-remove-choice"));
      sentryUi.removing = null; sentryUi.note = "The camera is removed."; sentryUi.noteTone = "ok";
      window.location.hash = "#/sentry"; sentryPipTick();
    } catch (error) { sentryWarn(error); sentryPaint(); }
  }));
}
/* SENTRY-FACE-END */

/* ------------------------------------------------------------------ *
 *  boot
 * ------------------------------------------------------------------ */

/** A shared book's address (#/library/book/<id>) opens it in the Library. */
function libraryBookFromHash() {
  // The Arcade is a tab of Melee now; old links to its own room land there.
  if (window.location.hash === "#/ward/melee") {
    history.replaceState(null, "", "#/games/arcade");
    render();
    return true;
  }
  const m = /^#\/library\/book\/([^/?#]+)$/.exec(window.location.hash);
  if (!m) return false;
  const id = decodeURIComponent(m[1]);
  history.replaceState(null, "", "#/library");
  const known = libraryRecent().find((b) => String(b.id) === id);
  render();
  libraryOpen(id, known || { title: "", authors: [] });
  return true;
}
window.addEventListener("hashchange", () => {
  if (libraryBookFromHash()) return;
  // De-klunk: this used to paint a "Loading…" frame that render()
  // replaced in the same task — a visible flash on every walk between
  // rooms, for a load that never happens (render is synchronous and
  // local). Just render.
  render();
});
// The desktop Search field stays hidden (index.html) until it works; when it
// returns, bind it here again. The bell beside the clock is real: it opens the
// notifications inbox and carries the unread count.

bindShell();
dp0Init();
refreshAll();
setInterval(refreshAll, 10000);
libraryBookFromHash();
// The "Watching" pip lives outside every face: it is on the page on every
// route, and it asks the Core (never a camera) who is being watched.
sentryPipTick();
setInterval(sentryPipTick, 8000);

if (location.hostname === "localhost" || location.protocol === "file:") {
  console.log('%c🧠 The brain is the node.', 'color: #5E2B97; font-size: 16px;');
}

/* ------------------------------------------------------------------ *
 *  Batch B faces (Wave 3B) — Know 4, Invite 6, Rooms 10, Commons 14,
 *  Shops 15, Meetings 16, Workbench 18, The Fair 21, The Wall 31.
 *  The pure hearts live in faces.js (window.MacksieFaces); everything
 *  here is state, rendering and binding, in the Mail face's idiom:
 *  one plain sentence at the top, labelled controls, a visible way
 *  out (the butterfly and the rail never leave), the Core's own
 *  sentences spoken whole, and a draft kept on every refusal.
 * ------------------------------------------------------------------ */

function bbRepaint(route, renderFn, bindFn) {
  if (currentPage() !== route) return;
  const el = document.getElementById("page");
  if (!el) return;
  const html = renderFn();
  el.innerHTML = html;
  // keep the routine refresh's memory in step, so it does not redraw
  // what a face just drew for itself
  lastPageHtml = html; lastPageRoute = route;
  bindFn();
  dp0AfterRender(route);
}
function bbHead(title, sub, intro, state) {
  return `
    <h1 class="page-title">${escapeHtml(title)}</h1>
    <p class="page-sub">${escapeHtml(sub)}</p>
    ${intro ? `<p class="hint">${escapeHtml(intro)}</p>` : ""}
    ${state.error ? (typeof roomErrorHtml === "function" ? roomErrorHtml(state.error) : `<div class="banner bad">${escapeHtml(state.error)}</div>`) : ""}
    ${state.note ? `<div class="form-note ${escapeHtml(state.noteTone || "")}">${escapeHtml(state.note)}</div>` : ""}`;
}
function bbLoading(state, what) {
  // When the Core said why (bbHead shows its sentence), say nothing more.
  if (state.failed && state.error) return "";
  return state.failed ? `<p class="hint fetch-fail">${escapeHtml(what)} did not load. Try again in a moment.</p>` : `<p class="hint">${escapeHtml(what)} are loading&hellip;</p>`;
}

/* ---------------- Know — space 4 ---------------- */
let knowState = { list: null, board: null, loading: false, failed: false, error: null, note: "", noteTone: "", draftBody: "", replyTo: null, firstStep: null, firstDraft: "" };
function renderKnowFace() {
  let body = "";
  if (knowState.board) {
    const b = knowState.board;
    body = `
      <h2 class="section-title">${escapeHtml(b.topicName || b.board.name || "A board")}</h2>
      ${b.topicRules ? `<p class="hint">${escapeHtml(b.topicRules)}</p>` : ""}
      <div class="item-list">${b.posts.map((p) => {
        const parent = p.parentPostId ? b.posts.find((q) => q.postId === p.parentPostId) : null;
        return `
        <div class="item" ${p.parentPostId ? `style="margin-left:28px"` : ""}>
          <div class="item-title"><span>${escapeHtml(p.author)}</span>${p.held ? `<span class="badge warn">Held</span>` : ""}</div>
          ${parent ? `<div class="item-meta">A reply to ${escapeHtml(parent.author)}.</div>` : ""}
          <p style="white-space:pre-wrap">${escapeHtml(p.body)}</p>
          ${p.heldWords ? `<div class="item-meta">${escapeHtml(p.heldWords)}</div>` : ""}
          <div class="item-meta">${escapeHtml(FacesLib.mailDateWords(p.createdAtUnix))}</div>
          ${!p.parentPostId ? `<div class="item-actions"><button class="btn" data-know-reply="${escapeHtml(p.postId)}">Reply</button></div>` : ""}
        </div>`;
      }).join("") || emptyHintHtml(`No posts stand on this board yet.`)}</div>
      <h2 class="section-title">Speak on this board</h2>
      ${knowState.replyTo ? `<p class="hint">Replying to ${escapeHtml((b.posts.find((q) => q.postId === knowState.replyTo) || {}).author || "a post")}.</p>
      <div class="item-actions"><button class="btn" id="know-reply-cancel">Not a reply</button></div>` : ""}
      <label class="field"><span>Your post</span><textarea id="know-body" rows="4">${escapeHtml(knowState.draftBody)}</textarea></label>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="know-post">Post it</button>
        <button class="btn" id="know-back">The boards</button>
      </div>`;
  } else if (!knowState.list) {
    body = bbLoading(knowState, "The boards");
  } else {
    if (knowState.firstStep && knowState.firstStep.required && knowState.firstStep.ready) {
      body += `
      <div class="item">
        <div class="item-title"><span>Your first words</span></div>
        <p class="hint">${escapeHtml(FacesLib.FIRST_COMMENT_WORDS)}</p>
        <label class="field"><span>Your first comment</span><textarea id="know-first-body" rows="3">${escapeHtml(knowState.firstDraft)}</textarea></label>
        <div class="item-actions" style="margin-top:10px"><button class="btn" id="know-first-post">Post your first comment</button></div>
      </div>`;
    }
    body = knowState.list.boards.length === 0
      ? `${emptyStateHtml("No boards stand yet: a board is founded when a seed is planted and answered.", "", "compact")}`
      : `<div class="item-list">${knowState.list.boards.map((b) => `
        <div class="item" data-know-board="${escapeHtml(b.topicId)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(b.name || b.gift || "A board")}</span></div>
          <div class="item-meta">Founded by ${escapeHtml(b.inviter)} with ${escapeHtml(b.invitee)}${b.foundedAtUnix ? ` · ${escapeHtml(FacesLib.mailDateWords(b.foundedAtUnix))}` : ""}</div>
        </div>`).join("")}</div>`;
  }
  return bbHead("Lantern", "The boards: open discussions anyone can read.", "Choose a board to read it, and post under your own name.", knowState) + body;
}
async function loadKnowFace() {
  if (knowState.loading) return;
  knowState.loading = true;
  try {
    knowState.list = await dp0Faces().boardsList();
    try { knowState.firstStep = await dp0Faces().joiningFirstComment(); } catch (error) { knowState.firstStep = null; }
    knowState.failed = false; knowState.error = null;
  } catch (error) { knowState.failed = true; knowState.error = playCleanError(error); }
  knowState.loading = false;
  bbRepaint("know", renderKnowFace, bindKnowFace);
}
function bindKnowFace() {
  document.querySelectorAll("[data-know-board]").forEach((item) => {
    item.addEventListener("click", async () => {
      try { knowState.board = await dp0Faces().boardRead(item.getAttribute("data-know-board")); knowState.error = null; }
      catch (error) { knowState.error = playCleanError(error); }
      bbRepaint("know", renderKnowFace, bindKnowFace);
    });
  });
  document.getElementById("know-back")?.addEventListener("click", () => { knowState.board = null; knowState.replyTo = null; bbRepaint("know", renderKnowFace, bindKnowFace); loadKnowFace(); });
  document.querySelectorAll("[data-know-reply]").forEach((item) => {
    item.addEventListener("click", () => { knowState.replyTo = item.getAttribute("data-know-reply"); bbRepaint("know", renderKnowFace, bindKnowFace); });
  });
  document.getElementById("know-reply-cancel")?.addEventListener("click", () => { knowState.replyTo = null; bbRepaint("know", renderKnowFace, bindKnowFace); });
  document.getElementById("know-first-body")?.addEventListener("input", (e) => { knowState.firstDraft = e.target.value; });
  document.getElementById("know-first-post")?.addEventListener("click", async () => {
    const text = (document.getElementById("know-first-body")?.value ?? knowState.firstDraft).trim();
    if (!text) { knowState.note = "Write your first comment first: the box is empty."; knowState.noteTone = "err"; bbRepaint("know", renderKnowFace, bindKnowFace); return; }
    knowState.firstDraft = text;
    try {
      await dp0Faces().joiningPostFirstComment(text);
      knowState.firstDraft = ""; knowState.firstStep = null; knowState.note = "Your first comment stands. Your joining is done."; knowState.noteTone = "ok"; knowState.error = null;
    } catch (error) { knowState.note = playCleanError(error); knowState.noteTone = "err"; }
    bbRepaint("know", renderKnowFace, bindKnowFace);
  });
  document.getElementById("know-body")?.addEventListener("input", (e) => { knowState.draftBody = e.target.value; });
  document.getElementById("know-post")?.addEventListener("click", async () => {
    const bodyText = (document.getElementById("know-body")?.value ?? knowState.draftBody).trim();
    if (!bodyText) { knowState.note = "Write your post first: the box is empty."; knowState.noteTone = "err"; bbRepaint("know", renderKnowFace, bindKnowFace); return; }
    if (!knowState.board) return;
    knowState.draftBody = bodyText;
    try {
      await dp0Faces().boardPost(knowState.board.board.topicId, bodyText, knowState.replyTo);
      knowState.replyTo = null;
      knowState.draftBody = ""; knowState.note = "Posted. Your words stand on the board."; knowState.noteTone = "ok"; knowState.error = null;
      knowState.board = await dp0Faces().boardRead(knowState.board.board.topicId);
    } catch (error) { knowState.note = playCleanError(error); knowState.noteTone = "err"; }
    bbRepaint("know", renderKnowFace, bindKnowFace);
  });
  if (FacesLib.loadGate(knowState, !!(knowState.list || knowState.board), Date.now())) loadKnowFace();
}

/* ---------------- Invite — space 6 ---------------- */
let inviteState = { standing: null, issued: null, waiting: null, waitingFailed: "", waitingHidden: false, loading: false, failed: false, error: null, note: "", noteTone: "", draftInvitee: "" };
function inviteWaitingHtml() {
  const st = inviteState;
  if (!st.standing || st.standing.invitesLeft !== null || st.waitingHidden) return "";
  let inner;
  if (st.waitingFailed) inner = `<p class="hint">${escapeHtml(st.waitingFailed)}</p>`;
  else if (!st.waiting) inner = `<p class="hint">Reading the waiting list…</p>`;
  else if (!st.waiting.length) inner = `<p class="hint">${escapeHtml(FacesLib.WAITING_EMPTY_WORDS)}</p>`;
  else inner = st.waiting.map((w) => `<div class="item"><div class="item-title"><span>${escapeHtml(w.name || "A name left blank")}</span></div>
      <div class="item-meta">${w.place ? `${escapeHtml(w.place)} · ` : "No place given · "}${w.createdAtUnix ? `asked ${escapeHtml(FacesLib.mailDateWords(w.createdAtUnix))}` : "date not known"}</div></div>`).join("");
  return `<h2 class="section-title">Waiting on the Scroll</h2><p class="hint">${escapeHtml(FacesLib.WAITING_WORDS)}</p>${inner}`;
}
/* ---------------- Dù, the Fairy's Glade: your settings ---------------- *
 * Founder 2026-12-18: "du is just settings, themes, etc.. invites... make it
 * dope". No AI anywhere. One page that gathers every setting in plain words. */
function duTile(icon, title, line, body) {
  const svg = window.MacksieIcons ? window.MacksieIcons.uiIconSvg(icon, 22) : "";
  return `<section class="du-tile"><header><span class="du-ic" aria-hidden="true">${svg}</span><div><h3>${escapeHtml(tr(title))}</h3><p>${escapeHtml(tr(line))}</p></div></header>${body}</section>`;
}
function renderDuFace() {
  const theme = window.MacksieShellV2 ? window.MacksieShellV2.currentTheme() : "dark";
  const i18n = window.MacksieI18n;
  const lang = i18n ? i18n.lang() : "en";
  const langs = (i18n ? i18n.LANGS : [["en", "English"]])
    .map(([code, name]) => `<button type="button" class="du-chip${code === lang ? " on" : ""}" data-du-lang="${code}" aria-pressed="${code === lang}">${escapeHtml(name)}</button>`).join("");
  const link = (href, words) => `<a class="du-link" href="${href}">${escapeHtml(tr(words))} <span aria-hidden="true">&rsaquo;</span></a>`;
  const who = state.identity && (state.identity.display_name || state.identity.name);
  return `<div class="du-glade">
    <header class="du-hero">
      <svg class="du-mark" viewBox="0 0 100 100" aria-hidden="true"><use href="#xu-symbol"></use></svg>
      <div><p class="du-kicker">${escapeHtml(tr("Dù · The Fairy's Glade"))}</p>
      <h1>${escapeHtml(tr(who ? `Welcome back, ${who}.` : "Make Macksie yours."))}</h1>
      <p class="du-sub">${escapeHtml(tr("Every setting in one place, in plain words. Nothing here is sold, tracked or shared."))}</p></div>
    </header>
    <div class="du-grid">
      ${duTile("sun", "Look and feel", "Dark or light, and how the butterfly sits.", `<div class="du-row">
        <button type="button" class="du-chip${theme === "dark" ? " on" : ""}" data-du-theme="dark" aria-pressed="${theme === "dark"}">${escapeHtml(tr("Dark theme"))}</button>
        <button type="button" class="du-chip${theme === "light" ? " on" : ""}" data-du-theme="light" aria-pressed="${theme === "light"}">${escapeHtml(tr("Light theme"))}</button></div>
        ${link("#/arrange", "Arrange my butterfly")}`)}
      ${duTile("globe", "Language", "Macksie speaks your language.", `<div class="du-row du-wrap">${langs}</div>`)}
      ${duTile("people", "Your account", "Your name, picture, password and sign-in.", `<button type="button" class="du-link" data-signin="1">${escapeHtml(tr("Open your account"))} <span aria-hidden="true">&rsaquo;</span></button>${link("#/kin", "Your Kin")}`)}
      ${duTile("bell", "Tidings", "What tells you, and when.", `${link("#/inbox", "Open Tidings")}`)}
      ${duTile("home", "Your devices", "This computer, your phone and your home server.", `${link("#/house", "This computer")}${link("#/sync", "Sync between devices")}`)}
      ${duTile("camera", "Cameras", "Turn an old phone into a camera. What it sees stays home.", `${link("#/sentry", "Open Sentry")}`)}
      ${duTile("shield", "Kids and teens", "A smaller, safe butterfly for young ones, with you in charge.", `<p class="du-soon">${escapeHtml(tr("Coming next: family accounts, a kids' butterfly and Teddy Quest."))}</p>`)}
      ${duTile("gift", "Invites", "Bring your people in.", `${link("#/invite", "Your invites")}`)}
    </div>
  </div>`;
}
function bindDuFace() {
  document.querySelectorAll("[data-du-theme]").forEach((b) => b.addEventListener("click", () => {
    window.MacksieShellV2?.applyTheme(b.dataset.duTheme);
    render();
  }));
  document.querySelectorAll("[data-du-lang]").forEach((b) => b.addEventListener("click", () => {
    window.MacksieI18n?.setLang(b.dataset.duLang);
    render();
  }));
}

/* ---------------- Office, the Chancery ---------------- *
 * Founder 2026-12-18: "build our own full featured software for everything
 * using what you can open source and credit". Docs, Sheets and Slides are
 * being built (docs/OFFICE.md); Lists, Calendar and Papers work today. */
function renderOfficeFace() {
  const tile = (href, icon, title, line, soon) => {
    const svg = window.MacksieIcons ? window.MacksieIcons.uiIconSvg(icon, 28) : "";
    const inner = `<span class="office-ic" aria-hidden="true">${svg}</span><h3>${escapeHtml(tr(title))}</h3><p>${escapeHtml(tr(line))}</p>${soon ? `<span class="office-soon">${escapeHtml(tr("Being built"))}</span>` : ""}`;
    return soon ? `<div class="office-tile soon" aria-disabled="true">${inner}</div>` : `<a class="office-tile" href="${href}">${inner}</a>`;
  };
  return `<div class="office">
    <header class="office-head"><p class="du-kicker">${escapeHtml(tr("Office · The Chancery"))}</p>
      <h1>${escapeHtml(tr("Write it, count it, show it."))}</h1>
      <p class="du-sub">${escapeHtml(tr("Your documents live on your home server, open Word, Excel and PowerPoint files, and can be edited together."))}</p></header>
    <div class="office-grid">
      ${tile("#/ward/docs", "doc", "Docs", "Letters, reports and stories.", false)}
      ${tile("#/ward/sheets", "grid", "Sheets", "Budgets, lists and numbers that add themselves up.", false)}
      ${tile("#/ward/slides", "slides", "Slides", "Talks and shows.", false)}
      ${tile("#/ward/notes", "note", "Notes", "Quick notes and checklists.", false)}
      ${tile("#/mylists", "list", "Lists and reminders", "To-dos, habits and reminders.", false)}
      ${tile("#/mylists", "calendar", "Calendar", "Days, events and deadlines.", false)}
    </div>
  </div>`;
}

function renderInviteFace() {
  let body = "";
  if (!inviteState.standing) {
    body = bbLoading(inviteState, "Your invites");
  } else {
    body = `
      <p class="hint">${escapeHtml(inviteState.standing.leftWords)} You have given ${inviteState.standing.invitesUsed} so far.</p>
      ${inviteState.issued ? `<div class="item"><div class="item-title"><span>An invite for ${escapeHtml(inviteState.issued.invitee)}</span></div>
        <div class="item-meta">Carry this code to them by hand: it is shown once, and it is theirs alone:</div>
        <p class="mono" style="white-space:pre-wrap">${escapeHtml(inviteState.issued.code)}</p>
        ${inviteState.issued.passLink ? `<div class="item-meta">Easier: send them this pass link. They open Macksie, choose Open a pass, and paste it. It works once.</div>
        <p class="mono" style="word-break:break-all">${escapeHtml(inviteState.issued.passLink)}</p>
        <div class="item-actions"><button class="btn" id="invite-pass-copy">Copy the pass link</button><button class="btn" id="invite-pass-short">Read it out instead</button></div>
        ${inviteState.issued.shortCode ? `<p>Say this: name <b>${escapeHtml(inviteState.issued.invitee)}</b>, code <b class="mono">${escapeHtml(inviteState.issued.shortCode)}</b></p>` : ""}` : ""}</div>` : ""}
      ${inviteWaitingHtml()}
      <h2 class="section-title">Give an invite</h2>
      <label class="field"><span>The name they will stand under</span><input type="text" id="invite-name" value="${escapeHtml(inviteState.draftInvitee)}" /></label>
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="invite-give">Give the invite</button></div>`;
  }
  return bbHead("Invite", "The member's invites: the door you hold open for your own people.", "An invite names one person and carries one code, shown once. The count below is the Core's own count of your giving.", inviteState) + body;
}
async function loadInviteFace() {
  if (inviteState.loading) return;
  inviteState.loading = true;
  try { inviteState.standing = await dp0Faces().inviteStanding(); inviteState.failed = false; inviteState.error = null; }
  catch (error) { inviteState.failed = true; inviteState.error = playCleanError(error); }
  if (inviteState.standing && inviteState.standing.invitesLeft === null) {
    try { inviteState.waiting = await dp0Faces().inviteWaiting(); inviteState.waitingFailed = ""; inviteState.waitingHidden = false; }
    catch (error) {
      const said = playCleanError(error);
      if (/HTTP 403|founders' to read/.test(String(error && error.message ? error.message : error))) { inviteState.waitingHidden = true; inviteState.waitingFailed = ""; }
      else inviteState.waitingFailed = "The waiting list could not be read just now. Your invites below still work. (" + said + ")";
    }
  } else { inviteState.waiting = null; inviteState.waitingFailed = ""; }
  inviteState.loading = false;
  bbRepaint("invite", renderInviteFace, bindInviteFace);
}
function bindInviteFace() {
  document.getElementById("invite-name")?.addEventListener("input", (e) => { inviteState.draftInvitee = e.target.value; });
  document.getElementById("invite-pass-copy")?.addEventListener("click", async () => {
    try { await navigator.clipboard.writeText(inviteState.issued.passLink); toast("Copied", "Send it only to them. It works once.", ""); }
    catch { toast("Not copied", "Select the link and copy it by hand.", ""); }
  });
  document.getElementById("invite-pass-short")?.addEventListener("click", async () => {
    try { inviteState.issued.shortCode = await dp0Faces().passShortCode(inviteState.issued.passId); }
    catch (error) { inviteState.note = playCleanError(error); inviteState.noteTone = "err"; }
    bbRepaint("invite", renderInviteFace, bindInviteFace);
  });
  document.getElementById("invite-give")?.addEventListener("click", async () => {
    const name = (document.getElementById("invite-name")?.value ?? inviteState.draftInvitee).trim();
    if (!name) { inviteState.note = "Write the name they will stand under first: the box is empty."; inviteState.noteTone = "err"; bbRepaint("invite", renderInviteFace, bindInviteFace); return; }
    inviteState.draftInvitee = name;
    try {
      inviteState.issued = await dp0Faces().inviteIssue(name);
      inviteState.draftInvitee = ""; inviteState.note = "The invite stands. Carry its code to them."; inviteState.noteTone = "ok"; inviteState.error = null;
      inviteState.standing = await dp0Faces().inviteStanding();
    } catch (error) { inviteState.note = playCleanError(error); inviteState.noteTone = "err"; }
    bbRepaint("invite", renderInviteFace, bindInviteFace);
  });
  if (FacesLib.loadGate(inviteState, !!inviteState.standing, Date.now())) loadInviteFace();
}

/* ---------------- Benevolence — space 5, the Gifts' boards ---------------- */
let benevolenceState = { list: null, board: null, openPlace: "", loading: false, failed: false, boardLoading: false, error: null, note: "", noteTone: "" };
function benevolenceCardHtml(c) {
  return `
    <div class="item">
      <div class="item-title"><span>${escapeHtml(c.title || "A card with no title")}</span><span class="badge neutral">${escapeHtml(c.kind)}</span><span class="badge info">${escapeHtml(c.state)}</span></div>
      ${c.words ? `<p style="white-space:pre-wrap">${escapeHtml(c.words)}</p>` : ""}
      <div class="item-meta">Posted by ${escapeHtml(c.author)}${c.band ? ` · size: ${escapeHtml(c.band)}` : ""}${c.hearthName ? ` · hearth: ${escapeHtml(c.hearthName)}` : ""}</div>
      ${c.riskNote ? `<div class="item-meta">${escapeHtml(c.riskNote)}</div>` : ""}
    </div>`;
}
function renderBenevolenceFace() {
  const st = benevolenceState;
  let body = "";
  if (st.board) {
    const b = st.board;
    body = `
      <h2 class="section-title">${escapeHtml(b.place)}</h2>
      ${b.words ? `<p class="hint">${escapeHtml(b.words)}</p>` : ""}
      ${b.emergency ? `<p class="hint"><b>${escapeHtml(b.emergency)}</b></p>` : ""}
      <p class="hint">${b.cards.length} ${b.cards.length === 1 ? "card stands" : "cards stand"} on this board${b.unmetNeeds ? `, and ${b.unmetNeeds} ${b.unmetNeeds === 1 ? "need has" : "needs have"} gone unmet` : ""}.</p>
      <div class="item-list">${b.cards.map(benevolenceCardHtml).join("") || emptyHintHtml("No cards stand on this board just now.")}</div>
      ${b.composted.length ? `<h2 class="section-title">Cards that have lapsed</h2><div class="item-list">${b.composted.map(benevolenceCardHtml).join("")}</div>` : ""}
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="benevolence-back">Back to all boards</button></div>`;
  } else if (st.boardLoading) {
    body = `<p class="hint">The board for ${escapeHtml(st.openPlace)} is being fetched&hellip;</p>`;
  } else if (!st.list) {
    body = bbLoading(st, "The boards");
  } else {
    body = st.list.length === 0
      ? emptyStateHtml("No boards stand yet. A board appears for a place when its first card is posted.", "", "compact")
      : `<div class="item-list">${st.list.map((p) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(p.place)}</span></div>
          <div class="item-meta">${p.open} open · ${p.cards} ${p.cards === 1 ? "card" : "cards"} in all · ${p.unmetNeeds} unmet ${p.unmetNeeds === 1 ? "need" : "needs"}</div>
          <div class="item-actions"><button class="btn small" data-benevolence-open="${escapeHtml(p.place)}">Open the board for ${escapeHtml(p.place)}</button></div>
        </div>`).join("")}</div>`;
  }
  return `<header class="module-head"><div><h1 class="page-title ward-title">Gifts</h1><p class="page-sub">${escapeHtml(FacesLib.BENEVOLENCE_INTRO)}</p></div></header>
    ${st.error ? (typeof roomErrorHtml === "function" ? roomErrorHtml(st.error) : `<div class="banner bad">${escapeHtml(st.error)}</div>`) : ""}
    ${body}
    <div class="item-actions" style="margin-top:10px"><a class="btn secondary" href="#/ward/patronage">Patronage: campaigns and support</a></div>`;
}
async function loadBenevolenceFace() {
  const st = benevolenceState;
  if (st.loading) return;
  st.loading = true;
  try { st.list = await dp0Faces().benevolenceBoards(); st.failed = false; st.error = null; }
  catch (error) { st.failed = true; st.error = `The boards could not be read just now. ${playCleanError(error)}`; }
  st.loading = false;
  bbRepaint("ward/benevolence", renderBenevolenceFace, bindBenevolenceFace);
}
async function openBenevolenceBoard(place) {
  const st = benevolenceState;
  st.openPlace = place; st.boardLoading = true; st.error = null;
  bbRepaint("ward/benevolence", renderBenevolenceFace, bindBenevolenceFace);
  try { st.board = await dp0Faces().benevolenceBoard(place); }
  catch (error) { st.board = null; st.error = `The board for ${place} could not be read just now. ${playCleanError(error)}`; }
  st.boardLoading = false;
  bbRepaint("ward/benevolence", renderBenevolenceFace, bindBenevolenceFace);
}
function bindBenevolenceFace() {
  document.querySelectorAll("[data-benevolence-open]").forEach((btn) => {
    btn.addEventListener("click", () => openBenevolenceBoard(btn.getAttribute("data-benevolence-open")));
  });
  document.getElementById("benevolence-back")?.addEventListener("click", () => {
    benevolenceState.board = null; benevolenceState.error = null;
    bbRepaint("ward/benevolence", renderBenevolenceFace, bindBenevolenceFace);
    loadBenevolenceFace();
  });
  if (FacesLib.loadGate(benevolenceState, !!benevolenceState.list, Date.now())) loadBenevolenceFace();
}

/* ---------------- Tavern hand-off (Lane Tavern, 2026-12-22) ----------------
 * Rooms (space 10) is Tavern now, the framed React room at #/ward/tavern.
 * The shell names the room to open through one localStorage key (the
 * frame is the same origin); renderRoomsFace below stays for reference
 * but no route reaches it. */
const TAVERN_OPEN_KEY = "macksie.tavern.open";
function tavernOpenRoom(topicId) {
  try { if (topicId) window.localStorage.setItem(TAVERN_OPEN_KEY, String(topicId)); } catch { /* no store: Tavern opens on its lobby */ }
  window.location.hash = "#/ward/tavern";
}

/* ---------------- Rooms — space 10 ---------------- */
let roomsState = { list: null, room: null, joined: false, loading: false, failed: false, error: null, note: "", noteTone: "", draftBody: "", draftWorn: "" };
let roomsHeartbeatTimer = null;
function stopRoomsHeartbeat() { if (roomsHeartbeatTimer) { clearInterval(roomsHeartbeatTimer); roomsHeartbeatTimer = null; } }
function startRoomsHeartbeat() {
  stopRoomsHeartbeat();
  roomsHeartbeatTimer = setInterval(async () => {
    if (currentPage() !== "rooms" || !roomsState.room || !roomsState.joined) { stopRoomsHeartbeat(); return; }
    try {
      await dp0Faces().roomHeartbeat(roomsState.room.topicId);
      const fresh = await dp0Faces().roomRead(roomsState.room.topicId);
      if (fresh && currentPage() === "rooms") { roomsState.room = fresh; bbRepaint("rooms", renderRoomsFace, bindRoomsFace); }
    } catch (error) { /* a missed heartbeat shows at the next join or read */ }
  }, 20000);
}
function renderRoomsFace() {
  let body = "";
  if (roomsState.room) {
    const r = roomsState.room;
    const me = roomsState.list ? roomsState.list.member : "";
    body = `
      <h2 class="section-title">${escapeHtml(r.name)}</h2>
      <p class="hint">Host: ${escapeHtml(r.host)} · Door: ${escapeHtml(r.door)} · This room keeps its last ${r.keptStretch} lines.</p>
      <p class="hint">${escapeHtml(r.slowWords)} ${escapeHtml(r.trollWords)}</p>
      <p class="hint">Standing here: ${r.presence.map((p) => escapeHtml(p.wornName)).join(", ") || "no one yet"}</p>
      ${r.isPublic ? `<p class="hint">${escapeHtml(FacesLib.ROOMS_PUBLIC_WORDS)}</p><div class="item-actions"><button class="btn small" id="room-copy-link">Copy link to this room</button></div>` : ""}
      <div class="item-list">${(r.messages || []).map((m) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(m.wornName)}</span>${m.pinned ? `<span class="badge neutral">Pinned to the board</span>` : ""}</div>
          <p style="white-space:pre-wrap">${escapeHtml(m.body)}</p>
          <div class="item-actions">
            <button class="btn small" data-room-rise="${m.id}">Rise</button>
            <button class="btn small" data-room-pin="${m.id}">Pin to the board</button>
          </div>
        </div>`).join("") || emptyHintHtml(`No lines stand in the kept stretch yet.`)}</div>
      ${dp0IsTroll() && !roomsState.joined ? `
      <h2 class="section-title">Speak in this room</h2>
      <p class="hint">You can read here as you are. To speak, save your account: a name and a password. You stay a troll, now a named one.</p>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn primary" id="room-save-first">Save your account</button>
        <button class="btn" id="room-back">The rooms</button>
      </div>` : roomsState.joined ? `
      <h2 class="section-title">Speak in this room</h2>
      <label class="field"><span>Your line</span><textarea id="room-body" rows="3">${escapeHtml(roomsState.draftBody)}</textarea></label>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="room-post">Speak</button>
        <button class="btn" id="room-leave">Leave the room</button>
        <button class="btn" id="room-back">The rooms</button>
      </div>` : `
      <h2 class="section-title">Stand in this room</h2>
      <label class="field"><span>The name you wear here (your own name if left empty)</span><input type="text" id="room-worn" value="${escapeHtml(roomsState.draftWorn)}" /></label>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="room-join">Join the room</button>
        <button class="btn" id="room-back">The rooms</button>
      </div>`}
      ${me === r.host ? `<div class="item-actions" style="margin-top:10px"><button class="btn" id="room-close">Close the room (host)</button></div>` : ""}`;
  } else if (!roomsState.list) {
    body = bbLoading(roomsState, "The rooms");
  } else {
    body = roomsState.list.rooms.length === 0
      ? `${emptyStateHtml("No rooms stand open. A room opens beside a board, by that board's host.", "", "compact")}`
      : `<div class="item-list">${roomsState.list.rooms.map((r) => `
        <div class="item" data-room-open="${escapeHtml(r.topicId)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(r.name)}</span><span class="badge neutral">${escapeHtml(r.door)}</span></div>
          <div class="item-meta">Host ${escapeHtml(r.host)} · ${r.presence.length} standing here · ${escapeHtml(r.slowWords)}</div>
        </div>`).join("")}</div>`;
  }
  return bbHead("Rooms", "Chatrooms: many voices in one room, talking as it happens.", FacesLib.ROOMS_INTRO, roomsState) + body;
}
async function loadRoomsFace() {
  if (roomsState.loading) return;
  roomsState.loading = true;
  try { roomsState.list = await dp0Faces().roomsList(); roomsState.failed = false; roomsState.error = null; }
  catch (error) { roomsState.failed = true; roomsState.error = playCleanError(error); }
  roomsState.loading = false;
  bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
}
function dp0IsTroll() {
  const member = dp0.session && dp0.session.member ? dp0.session.member() : null;
  return !!(member && member.troll);
}
/** The shareable address of a public room: this house's own /rooms/<id>. */
function roomShareUrl(link) {
  return "https://macksie.com" + link;
}
function bindRoomsFace() {
  document.getElementById("room-save-first")?.addEventListener("click", () => dp0SaveDialog());
  document.getElementById("room-copy-link")?.addEventListener("click", async () => {
    const link = roomsState.room && roomsState.room.link;
    if (!link) return;
    try { await navigator.clipboard.writeText(roomShareUrl(link)); toast("Copied", "Anyone can open this link and read the room.", ""); }
    catch { toast("Could not copy", roomShareUrl(link), ""); }
  });
  document.querySelectorAll("[data-room-open]").forEach((item) => {
    item.addEventListener("click", async () => {
      try { roomsState.room = await dp0Faces().roomRead(item.getAttribute("data-room-open")); roomsState.joined = false; roomsState.error = null; }
      catch (error) { roomsState.error = playCleanError(error); }
      bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
    });
  });
  document.getElementById("room-back")?.addEventListener("click", () => { stopRoomsHeartbeat(); roomsState.room = null; roomsState.joined = false; bbRepaint("rooms", renderRoomsFace, bindRoomsFace); loadRoomsFace(); });
  document.getElementById("room-worn")?.addEventListener("input", (e) => { roomsState.draftWorn = e.target.value; });
  document.getElementById("room-body")?.addEventListener("input", (e) => { roomsState.draftBody = e.target.value; });
  document.getElementById("room-join")?.addEventListener("click", async () => {
    try {
      await dp0Faces().roomJoin(roomsState.room.topicId, roomsState.draftWorn);
      roomsState.joined = true; roomsState.note = "You stand in the room."; roomsState.noteTone = "ok"; roomsState.error = null;
      roomsState.room = await dp0Faces().roomRead(roomsState.room.topicId);
      startRoomsHeartbeat();
    } catch (error) { roomsState.note = playCleanError(error); roomsState.noteTone = "err"; }
    bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
  });
  document.getElementById("room-leave")?.addEventListener("click", async () => {
    try { await dp0Faces().roomLeave(roomsState.room.topicId); } catch (error) { /* leaving is leaving */ }
    stopRoomsHeartbeat(); roomsState.joined = false; roomsState.note = "You have left the room."; roomsState.noteTone = "ok";
    bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
  });
  document.getElementById("room-close")?.addEventListener("click", async () => {
    try { await dp0Faces().roomClose(roomsState.room.topicId); stopRoomsHeartbeat(); roomsState.room = null; roomsState.joined = false; roomsState.list = null; roomsState.note = "The room is closed."; roomsState.noteTone = "ok"; }
    catch (error) { roomsState.note = playCleanError(error); roomsState.noteTone = "err"; }
    bbRepaint("rooms", renderRoomsFace, bindRoomsFace); loadRoomsFace();
  });
  document.getElementById("room-post")?.addEventListener("click", async () => {
    const text = (document.getElementById("room-body")?.value ?? roomsState.draftBody).trim();
    if (!text) { roomsState.note = "Write a line first: the box is empty."; roomsState.noteTone = "err"; bbRepaint("rooms", renderRoomsFace, bindRoomsFace); return; }
    roomsState.draftBody = text;
    try {
      await dp0Faces().roomPost(roomsState.room.topicId, text);
      roomsState.draftBody = ""; roomsState.note = ""; roomsState.error = null;
      roomsState.room = await dp0Faces().roomRead(roomsState.room.topicId);
    } catch (error) { roomsState.note = playCleanError(error); roomsState.noteTone = "err"; }
    bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
  });
  document.querySelectorAll("[data-room-rise]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      try {
        const answer = await dp0Faces().roomMark(roomsState.room.topicId, Number(btn.getAttribute("data-room-rise")), "rise");
        roomsState.note = answer.placed ? `Your Rise stands: this line carries ${answer.rise}.` : "Your Rise is lifted."; roomsState.noteTone = "ok";
      } catch (error) { roomsState.note = playCleanError(error); roomsState.noteTone = "err"; }
      bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
    });
  });
  document.querySelectorAll("[data-room-pin]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      try {
        await dp0Faces().roomPin(roomsState.room.topicId, Number(btn.getAttribute("data-room-pin")));
        roomsState.note = "Pinned: the line now stands on the board."; roomsState.noteTone = "ok"; roomsState.error = null;
        roomsState.room = await dp0Faces().roomRead(roomsState.room.topicId);
      } catch (error) { roomsState.note = playCleanError(error); roomsState.noteTone = "err"; }
      bbRepaint("rooms", renderRoomsFace, bindRoomsFace);
    });
  });
  if (FacesLib.loadGate(roomsState, !!(roomsState.list || roomsState.room), Date.now())) loadRoomsFace();
}


/* ---------------- Comments everywhere — Run #10, Lane C2 ----------------
 * One panel shape for the shared comment threads Lane C built
 * roads for (here: Work posts and the Plaza wall's pictures;
 * the Herald, Harp, and Forge faces live in the framed rooms,
 * whose own panels ride the same roads): the thread in the
 * order the words were spoken, a labelled box to add a word,
 * and — for the target's owner alone — the held comments with
 * the release valve. The Core answers the held list only to
 * the owner, so the panel asks for it and shows the valve only
 * when the Core answers. An empty box is refused in plain
 * words, never silence. */

function threadPanelState() {
  return { open: false, comments: null, held: null, draft: "", note: "", noteTone: "", error: null };
}

async function loadThreadPanel(panel, surface, first, second) {
  panel.comments = await dp0Faces().threadComments(surface, first, second);
  panel.error = null;
  try { panel.held = await dp0Faces().threadHeldComments(surface, first, second); }
  catch (error) { panel.held = null; }
}

function threadPanelHtml(panel, key, surface, first, second) {
  if (!panel || !panel.open) return "";
  const held = Array.isArray(panel.held) ? panel.held : null;
  const list = panel.error
    ? `<p class="hint">${escapeHtml(panel.error)}</p>`
    : panel.comments === null
      ? `<p class="hint">The comments are being fetched&hellip;</p>`
      : panel.comments.length === 0
        ? `<p class="hint">${escapeHtml(FacesLib.COMMENTS_EMPTY_WORDS)}</p>`
        : `<div class="item-list">${panel.comments.map((c) => `
          <div class="item">
            <div class="item-title"><span>${escapeHtml(c.author)}</span><span class="badge neutral">${escapeHtml(toLocal(c.at))}</span></div>
            <p>${escapeHtml(c.held ? `${c.body} (held for the Table)` : c.body)}</p>
          </div>`).join("")}</div>`;
  const heldBlock = held && held.length ? `
    <h3>${escapeHtml(FacesLib.COMMENT_HELD_WORDS)}</h3>
    <p class="hint">${escapeHtml(FacesLib.COMMENT_HELD_LINE)}</p>
    <div class="item-list">${held.map((c) => `
      <div class="item">
        <div class="item-title"><span>${escapeHtml(c.author)}</span></div>
        <p>${escapeHtml(c.body)}</p>
        <div class="item-actions">
          <button class="btn small" data-thread-place="${escapeHtml(key)}" data-surface="${escapeHtml(surface)}" data-first="${escapeHtml(first)}" data-second="${escapeHtml(second || "")}" data-comment="${escapeHtml(c.id)}" data-place="1">Release: publish this comment</button>
          <button class="btn small" data-thread-place="${escapeHtml(key)}" data-surface="${escapeHtml(surface)}" data-first="${escapeHtml(first)}" data-second="${escapeHtml(second || "")}" data-comment="${escapeHtml(c.id)}" data-place="0">Refuse: remove this comment</button>
        </div>
      </div>`).join("")}</div>` : "";
  return `
  <div class="thread-panel">
    <h3>Comments</h3>
    <p class="hint">${escapeHtml(FacesLib.COMMENTS_INTRO)}</p>
    ${list}
    ${heldBlock}
    <label class="field"><span>${escapeHtml(FacesLib.COMMENT_BOX_LABEL)}</span><textarea data-thread-draft="${escapeHtml(key)}" rows="3" placeholder="${escapeHtml(FacesLib.COMMENT_BOX_PLACEHOLDER)}">${escapeHtml(panel.draft)}</textarea></label>
    ${panel.note ? `<div class="form-note ${escapeHtml(panel.noteTone || "")}">${escapeHtml(panel.note)}</div>` : ""}
    <div class="item-actions" style="margin-top:10px"><button class="btn small" data-thread-post="${escapeHtml(key)}" data-surface="${escapeHtml(surface)}" data-first="${escapeHtml(first)}" data-second="${escapeHtml(second || "")}">Post comment</button></div>
  </div>`;
}

function bindThreadPanels(panelFor, repaint) {
  document.querySelectorAll("[data-thread-open]").forEach((btn) => btn.addEventListener("click", async () => {
    const key = btn.getAttribute("data-thread-open");
    const panel = panelFor(key);
    panel.open = !panel.open;
    if (panel.open && panel.comments === null && !panel.error) {
      repaint();
      try { await loadThreadPanel(panel, btn.getAttribute("data-surface"), btn.getAttribute("data-first"), btn.getAttribute("data-second") || ""); }
      catch (error) { panel.error = playCleanError(error); }
    }
    repaint();
  }));
  document.querySelectorAll("[data-thread-draft]").forEach((box) => box.addEventListener("input", (e) => {
    const panel = panelFor(box.getAttribute("data-thread-draft"));
    if (panel) panel.draft = e.target.value;
  }));
  document.querySelectorAll("[data-thread-post]").forEach((btn) => btn.addEventListener("click", async () => {
    const key = btn.getAttribute("data-thread-post");
    const panel = panelFor(key);
    const box = document.querySelector(`[data-thread-draft="${CSS.escape(key)}"]`);
    const body = (box ? box.value : panel.draft).trim();
    if (!body) { panel.note = FacesLib.COMMENT_EMPTY_WORDS; panel.noteTone = "err"; repaint(); return; }
    panel.draft = body;
    try {
      await dp0Faces().threadPostComment(btn.getAttribute("data-surface"), btn.getAttribute("data-first"), btn.getAttribute("data-second") || "", body, null);
      panel.draft = ""; panel.note = FacesLib.COMMENT_POSTED_WORDS; panel.noteTone = "ok";
      await loadThreadPanel(panel, btn.getAttribute("data-surface"), btn.getAttribute("data-first"), btn.getAttribute("data-second") || "");
    } catch (error) { panel.note = playCleanError(error); panel.noteTone = "err"; }
    repaint();
  }));
  document.querySelectorAll("[data-thread-place]").forEach((btn) => btn.addEventListener("click", async () => {
    const key = btn.getAttribute("data-thread-place");
    const panel = panelFor(key);
    const place = btn.getAttribute("data-place") === "1";
    try {
      await dp0Faces().threadPlaceComment(btn.getAttribute("data-surface"), btn.getAttribute("data-first"), btn.getAttribute("data-second") || "", btn.getAttribute("data-comment"), place);
      panel.note = place ? FacesLib.COMMENT_RELEASED_WORDS : FacesLib.COMMENT_REFUSED_WORDS; panel.noteTone = "ok";
      await loadThreadPanel(panel, btn.getAttribute("data-surface"), btn.getAttribute("data-first"), btn.getAttribute("data-second") || "");
    } catch (error) { panel.note = playCleanError(error); panel.noteTone = "err"; }
    repaint();
  }));
}

/* ---------------- The Centre — space 33, the moderation seat ----------------
 * Lane B built the Centre's Core roads and this desk's
 * view-model shaping (faces.js); this is the rendered room:
 * the Table's case list with its verdicts, the Dark Side, and
 * the public ledger. It stands as its own room beside the
 * member's own Centre page (identity, devices, Kin), reached
 * from the Centre's detail panel on the butterfly. A member
 * who may not judge a case sees the plain words that say why
 * — never dead buttons. */

let centreState = { table: null, dark: null, ledger: null, wake: null, loading: false, failed: false, error: null, note: "", noteTone: "", expandedDark: false };
function renderCentreFace() {
  let body = "";
  if (!centreState.table) {
    body = bbLoading(centreState, "Centre");
  } else {
    const t = centreState.table;
    const seatBlock = t.seated
      ? `<p class="hint">${escapeHtml(FacesLib.CENTRE_SEATED_WORDS)}</p>
         <div class="item-actions"><button class="btn" id="centre-seat" data-sit="0">Leave the table</button></div>`
      : `<p class="hint">${escapeHtml(FacesLib.CENTRE_UNSEATED_WORDS)}</p>
         <div class="item-actions"><button class="btn" id="centre-seat" data-sit="1">Take your seat</button></div>`;
    const caseHtml = (c) => {
      const words = c.kind === "hunt"
        ? `<p>The words are sealed. The Table judges the act, never shows the thing.</p>`
        : `<p>${escapeHtml(c.body)}</p>`;
      const votes = c.votes.length ? `<div class="item-list">${c.votes.map((v) => `
        <div class="item-meta">${escapeHtml(v.member)}: ${escapeHtml(v.verdict)}${v.groundWords ? ` · ${escapeHtml(v.groundWords)}` : ""}${v.reason ? `: “${escapeHtml(v.reason)}”` : ""}</div>`).join("")}</div>` : "";
      let actions = "";
      if (c.status === "open") {
        actions = c.judgeBlock
          ? `<p class="hint">${escapeHtml(c.judgeBlock)}</p>`
          : `<label class="field"><span>${escapeHtml(FacesLib.CENTRE_REASON_LABEL)}</span><textarea data-centre-reason="${c.id}" rows="2" placeholder="Why this verdict stands"></textarea></label>
             ${(c.kind === "" || c.kind === "ordinary") ? `<label class="field"><span>${escapeHtml(FacesLib.CENTRE_GROUND_LABEL)}: needed only to remove</span><select data-centre-ground="${c.id}"><option value="">Choose a ground</option>${FacesLib.CENTRE_GROUNDS.map((g) => `<option value="${escapeHtml(g)}">${escapeHtml(g)}</option>`).join("")}</select></label>` : ""}
             <div class="item-actions">
               <button class="btn small" data-centre-vote="keep" data-case="${c.id}">Keep: the words stand</button>
               ${c.canCast ? `<button class="btn small" data-centre-vote="cast" data-case="${c.id}">Cast to the Dark Side: lawful, but behind the gate</button>` : ""}
               <button class="btn small" data-centre-vote="remove" data-case="${c.id}">Remove: the words are taken down</button>
             </div>`;
      }
      return `
      <div class="item">
        <div class="item-title"><span>Case ${c.id}</span><span class="badge neutral">${escapeHtml(c.verdictWords)}</span></div>
        ${words}
        <div class="item-meta">Spoken by ${escapeHtml(c.from)} · brought by ${escapeHtml(c.flaggedBy)}</div>
        ${c.countWords ? `<p class="hint">${escapeHtml(c.countWords)}</p>` : ""}
        ${votes}
        ${actions}
      </div>`;
    };
    const dark = centreState.dark;
    const darkBlock = !dark
      ? `<p class="hint">The Dark Side is being fetched&hellip;</p>`
      : dark.standing === "lit"
        ? (dark.items.length === 0
          ? `<p class="hint">Nothing stands in the dark. The gate has nothing to guard.</p>`
          : `<div class="item-list">${dark.items.map((item) => `
            <div class="item">
              <div class="item-title"><span>${escapeHtml(item.markWords || "Marked red")}</span><span class="badge neutral">Case ${item.caseId}</span></div>
              <p>${escapeHtml(item.body)}</p>
              <div class="item-meta">Spoken by ${escapeHtml(item.author)}</div>
              <div class="item-actions"><button class="btn small" data-centre-flag="${item.id}">Flag: harassment is moderated even here</button></div>
            </div>`).join("")}</div>`)
        : `<p class="hint">${escapeHtml(dark.line)}</p>`;
    body = `
      <h2 class="section-title">Your seat at the Table</h2>
      ${seatBlock}
      <h2 class="section-title">Open cases <span class="count">${t.openCases.length}</span></h2>
      ${t.openCases.length ? `<div class="item-list">${t.openCases.map(caseHtml).join("")}</div>` : `<p class="hint">${escapeHtml(FacesLib.CENTRE_NO_CASES_WORDS)}</p>`}
      ${t.decidedCases.length ? `<h2 class="section-title">Decided cases</h2><div class="item-list">${t.decidedCases.map(caseHtml).join("")}</div>` : ""}
      <h2 class="section-title">The Dark Side</h2>
      ${darkBlock}
      <h2 class="section-title">The public ledger</h2>
      ${centreState.ledger === null ? `<p class="hint">The ledger is being fetched&hellip;</p>`
        : centreState.ledger.count === 0 ? `<p class="hint">${escapeHtml(FacesLib.CENTRE_LEDGER_EMPTY_WORDS)}</p>`
        : `<div class="item-list">${centreState.ledger.lines.map((line) => `<div class="item"><div class="item-meta">${escapeHtml(line)}</div></div>`).join("")}</div>`}`;
  }
  if (centreState.wake) {
    body += `<h2 class="section-title">The wake server</h2>
      <p class="hint">${escapeHtml(centreState.wake.words)}</p>
      <p class="hint">${escapeHtml(centreState.wake.limit)}</p>`;
  }
  return bbHead("Centre: Heaven and Hell", "The moderation seat: where the Table's verdicts land.", FacesLib.CENTRE_INTRO, centreState) + body;
}
async function loadCentreFace() {
  if (centreState.loading) return;
  centreState.loading = true;
  try {
    centreState.table = await dp0Faces().centreTable();
    try { centreState.dark = await dp0Faces().centreDark(); } catch (error) { centreState.dark = FacesLib.darkSideView(null); }
    try { centreState.ledger = await dp0Faces().centreLedger(); } catch (error) { centreState.ledger = centreState.table ? centreState.table.ledger : null; }
    try { centreState.wake = await dp0Faces().wakeStatus(); } catch (error) { centreState.wake = null; }
    centreState.failed = false; centreState.error = null;
  } catch (error) { centreState.failed = true; centreState.error = playCleanError(error); }
  centreState.loading = false;
  bbRepaint("centre", renderCentreFace, bindCentreFace);
}
function bindCentreFace() {
  document.getElementById("centre-seat")?.addEventListener("click", async (e) => {
    const sit = e.currentTarget.getAttribute("data-sit") === "1";
    try {
      await dp0Faces().centreSeat(sit);
      centreState.note = sit ? "You sit at the Table. Your verdict counts." : "You have left the Table. The cases and the ledger are still yours to read.";
      centreState.noteTone = "ok"; centreState.table = null;
    } catch (error) { centreState.note = playCleanError(error); centreState.noteTone = "err"; }
    bbRepaint("centre", renderCentreFace, bindCentreFace); loadCentreFace();
  });
  document.querySelectorAll("[data-centre-vote]").forEach((btn) => btn.addEventListener("click", async () => {
    const caseId = Number(btn.getAttribute("data-case"));
    const verdict = btn.getAttribute("data-centre-vote");
    const reason = document.querySelector(`[data-centre-reason="${caseId}"]`)?.value || "";
    let ground = null;
    if (verdict === "remove") {
      const groundEl = document.querySelector(`[data-centre-ground="${caseId}"]`);
      if (groundEl) {
        if (!groundEl.value) { centreState.note = FacesLib.CENTRE_GROUND_WORDS; centreState.noteTone = "err"; bbRepaint("centre", renderCentreFace, bindCentreFace); return; }
        ground = FacesLib.centreGroundKey(groundEl.value);
      }
    }
    try {
      if (verdict === "cast") await dp0Faces().centreVote(caseId, "cast", reason, null);
      else await dp0Faces().centreVote(caseId, verdict, reason, ground);
      centreState.note = "Your verdict is spoken. The ledger carries it now."; centreState.noteTone = "ok"; centreState.table = null;
    } catch (error) { centreState.note = playCleanError(error); centreState.noteTone = "err"; }
    bbRepaint("centre", renderCentreFace, bindCentreFace); loadCentreFace();
  }));
  document.querySelectorAll("[data-centre-flag]").forEach((btn) => btn.addEventListener("click", async () => {
    try {
      await dp0Faces().centreFlagDark(Number(btn.getAttribute("data-centre-flag")));
      centreState.note = "Flagged. The Table will weigh these words again."; centreState.noteTone = "ok";
      try { centreState.dark = await dp0Faces().centreDark(); } catch (error) { /* the room stands as read */ }
    } catch (error) { centreState.note = playCleanError(error); centreState.noteTone = "err"; }
    bbRepaint("centre", renderCentreFace, bindCentreFace);
  }));
  if (FacesLib.loadGate(centreState, !!centreState.table, Date.now())) loadCentreFace();
}


/* The Commons business thread (Run #10, Lane C2): the thread
 * the business page always promised — the first comment founds
 * it — rendered on the business's own page, on the same
 * Plaza-backed directory roads Android's DirectoryScreens
 * uses. A removed or quarantined comment speaks its state in
 * plain words and shows no body; a collapsed comment keeps its
 * words behind the reader's own choice; every standing comment
 * can be flagged — harassment is moderated everywhere. */
function commonsThreadHtml(b) {
  const thread = commonsState.thread;
  if (!thread) return `<p class="hint">The comments are being fetched&hellip;</p>`;
  const list = !thread.materialized || thread.comments.length === 0
    ? emptyHintHtml(`No one has spoken here yet. The first word opens the thread.`)
    : `<div class="item-list">${thread.comments.map((c) => {
      const expanded = commonsState.expanded.includes(c.postId);
      const showBody = c.body !== null && (!c.collapsed || expanded);
      return `
      <div class="item">
        ${showBody ? `<p>${escapeHtml(c.body)}</p>` : ""}
        ${c.stateWords ? `<div class="item-meta">${escapeHtml(c.stateWords)}</div>` : ""}
        ${c.collapsed && c.body !== null && !expanded ? `<div class="item-actions"><button class="btn small" data-commons-expand="${escapeHtml(c.postId)}">Read the words</button></div>` : ""}
        <div class="item-meta">${escapeHtml(c.author)} · ${escapeHtml(toLocal(c.at))}</div>
        ${c.correctionLabel ? `<div class="item-meta">${escapeHtml(c.correctionLabel)}</div>` : ""}
        ${c.state !== "removed" && c.state !== "quarantined" ? `<div class="item-actions"><button class="btn small" data-commons-flag="${escapeHtml(c.postId)}">Flag</button></div>` : ""}
      </div>`;
    }).join("")}</div>`;
  return `
    ${list}
    <label class="field"><span>${escapeHtml(FacesLib.BUSINESS_COMMENT_BOX_LABEL)}</span><textarea id="commons-comment-body" rows="3" placeholder="Say something about this business">${escapeHtml(commonsState.threadDraft)}</textarea></label>
    <label class="field"><span>This is a correction</span><input type="checkbox" id="commons-comment-correction" ${commonsState.threadCorrection ? "checked" : ""} /></label>
    ${commonsState.threadNote ? `<div class="form-note ${escapeHtml(commonsState.threadNoteTone || "")}">${escapeHtml(commonsState.threadNote)}</div>` : ""}
    <div class="item-actions" style="margin-top:10px"><button class="btn" id="commons-comment-post">Post comment</button></div>`;
}
async function loadCommonsThread(bizId) {
  try {
    commonsState.thread = await dp0Faces().businessComments(bizId);
    commonsState.threadError = null;
  } catch (error) {
    commonsState.thread = { bizId, materialized: false, topicId: null, count: 0, comments: [] };
    commonsState.threadNote = playCleanError(error); commonsState.threadNoteTone = "err";
  }
  bbRepaint("commons", renderCommonsFace, bindCommonsFace);
}

/* ---------------- Commons — space 14 ---------------- */
let commonsState = { tree: null, room: null, coverage: null, coverageFailed: false, search: null, biz: null, loading: false, failed: false, error: null, note: "", noteTone: "", draftQuery: "", thread: null, threadError: null, threadDraft: "", threadCorrection: false, threadNote: "", threadNoteTone: "", expanded: [] };
function commonsCoverageHtml() {
  const f = dp0Faces();
  if (commonsState.coverageFailed) {
    return `<p class="hint fetch-fail">The directory's coverage could not be read.</p>`;
  }
  const c = commonsState.coverage;
  if (!c) return "";
  const fmt = f.commonsCountWords || ((n) => String(n));
  const dateWords = f.commonsDateWords || ((v) => String(v || ""));
  const head = `<p class="hint">The directory holds ${fmt(c.totalBusinesses)} businesses in its packs${c.regions.length ? `, from ${c.regions.length} regional pack${c.regions.length === 1 ? "" : "s"}` : ""}.</p>`;
  const records = c.totalRecords && c.totalRecords !== c.totalBusinesses
    ? `<p class="hint">The packs hold ${fmt(c.totalRecords)} records in all; some businesses stand in more than one pack, so the business count is the smaller number.</p>`
    : "";
  const rows = c.regions.length
    ? `<div class="item-list">${c.regions.map((r) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(r.region)}</span></div>
          <div class="item-meta">${fmt(r.count)} records${r.packVersion ? ` · pack ${escapeHtml(r.packVersion)}` : ""}${r.overtureRelease ? ` · release ${escapeHtml(r.overtureRelease)}` : ""}${r.ingestedAt ? ` · loaded ${escapeHtml(dateWords(r.ingestedAt))}` : ""}</div>
        </div>`).join("")}</div>`
    : emptyHintHtml(`No packs loaded.`);
  const honesty = `<p class="hint">These are the packs this computer has loaded. They are a count, not a promise that every business is listed.</p>`;
  const attribution = c.attribution ? `<p class="hint">${escapeHtml(c.attribution)}</p>` : "";
  return head + records + rows + honesty + attribution;
}

function renderCommonsFace() {
  let body = "";
  if (commonsState.biz) {
    const b = commonsState.biz;
    body = b.retired
      ? `${emptyStateHtml(b.words || "This listing has closed or moved in the directory's sources.", "", "compact")}
         <div class="item-actions" style="margin-top:10px"><button class="btn" id="commons-back">Back</button></div>`
      : `<h2 class="section-title">${escapeHtml(b.name)}</h2>
         <p class="hint">${escapeHtml(b.category)}${b.brand ? ` · ${escapeHtml(b.brand)}` : ""}</p>
         ${b.address.freeform ? `<p>${escapeHtml(b.address.freeform)}</p>` : ""}
         ${b.phones.map((p) => `<p class="hint">Phone: ${escapeHtml(p)}</p>`).join("")}
         ${b.websites.map((w) => `<p class="hint">Web: ${escapeHtml(w)}</p>`).join("")}
         ${b.anchorWords ? `<p class="hint">${escapeHtml(b.anchorWords)}</p>` : ""}
         <h2 class="section-title">Comments</h2>
         <p class="hint">${escapeHtml(FacesLib.BUSINESS_COMMENTS_INTRO)}</p>
         ${commonsThreadHtml(b)}
         <div class="item-actions" style="margin-top:10px"><button class="btn" id="commons-back">Back</button></div>`;
  } else if (commonsState.room) {
    const r = commonsState.room;
    body = `
      <h2 class="section-title">${escapeHtml(r.place ? r.place.name : "A place")}</h2>
      <p class="hint">${escapeHtml(r.light)} · ${r.memberCount} member${r.memberCount === 1 ? "" : "s"} stand here${r.handsRaised != null ? ` · ${r.handsRaised} hands raised` : ""}</p>
      ${r.chapter.welcomeWords ? `<p>${escapeHtml(r.chapter.welcomeWords)}</p>` : ""}
      <p class="hint">Chapter: ${escapeHtml(r.chapter.court || r.chapter.tier)}${r.chapter.steward ? ` · Steward: ${escapeHtml(r.chapter.steward)}` : ""}</p>
      ${r.businessesCount != null ? `<p class="hint">Businesses under this place: ${r.businessesCount}: search them below, or open the list.</p>
      <div class="item-actions"><button class="btn" id="commons-bizlist">The businesses here</button></div>` : ""}
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="commons-back">Back to the places</button></div>
      ${commonsState.search ? `<div class="item-list">${commonsState.search.businesses.map((s) => `
        <div class="item" data-commons-biz="${escapeHtml(s.id)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(s.name)}</span></div>
          <div class="item-meta">${escapeHtml(s.category)}${s.addressWords ? ` · ${escapeHtml(s.addressWords)}` : ""}</div>
        </div>`).join("") || emptyHintHtml(`No businesses stand in this list.`)}</div>` : ""}`;
  } else if (!commonsState.tree) {
    body = bbLoading(commonsState, "The places");
  } else {
    const t = commonsState.tree;
    body = `
      <h2 class="section-title">${escapeHtml(t.place ? t.place.name : "Earth")}</h2>
      <p class="hint">${escapeHtml(t.light)} · ${t.memberCount} member${t.memberCount === 1 ? "" : "s"}</p>
      ${t.ancestors.length ? `<p class="hint">${t.ancestors.map((a) => escapeHtml(a.name)).join(" · ")}</p>` : ""}
      <div class="item-list">${t.children.map((c) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(c.name)}</span></div>
          <div class="item-meta">${escapeHtml(c.light || "")}${c.memberCount != null ? ` · ${c.memberCount} members` : ""}</div>
          <div class="item-actions">
            <button class="btn small" data-commons-down="${escapeHtml(c.id)}">Places inside</button>
            <button class="btn small" data-commons-room="${escapeHtml(c.id)}">Its room</button>
          </div>
        </div>`).join("") || emptyHintHtml(`No places stand inside this one.`)}</div>
      <h2 class="section-title">Find a business</h2>
      ${commonsCoverageHtml()}
      <label class="field"><span>Business name</span><input type="text" id="commons-q" value="${escapeHtml(commonsState.draftQuery)}" /></label>
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="commons-search">Search the directory</button></div>
      ${commonsState.search ? `<div class="item-list">${commonsState.search.businesses.map((s) => `
        <div class="item" data-commons-biz="${escapeHtml(s.id)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(s.name)}</span></div>
          <div class="item-meta">${escapeHtml(s.category)}${s.addressWords ? ` · ${escapeHtml(s.addressWords)}` : ""}</div>
        </div>`).join("") || emptyHintHtml(`No business answers to that name.`)}</div>` : ""}`;
  }
  return bbHead("Commons", "The common ground: every place's chapter, and every business on the tree.", "Walk the places, stand in a place's room, and find any business in the directory: each with its own page.", commonsState) + body;
}
async function loadCommonsFace() {
  if (commonsState.loading) return;
  commonsState.loading = true;
  try {
    commonsState.tree = await dp0Faces().placesTree("pl:EARTH");
    try { commonsState.coverage = await dp0Faces().directoryCoverage(); commonsState.coverageFailed = false; } catch (error) { commonsState.coverage = null; commonsState.coverageFailed = true; }
    commonsState.failed = false; commonsState.error = null;
  } catch (error) { commonsState.failed = true; commonsState.error = playCleanError(error); }
  commonsState.loading = false;
  bbRepaint("commons", renderCommonsFace, bindCommonsFace);
}
function bindCommonsFace() {
  const openBiz = async (id) => {
    try { commonsState.biz = await dp0Faces().businessPage(id); commonsState.error = null; }
    catch (error) { commonsState.error = playCleanError(error); }
    commonsState.thread = null; commonsState.threadDraft = ""; commonsState.threadCorrection = false; commonsState.threadNote = ""; commonsState.threadNoteTone = ""; commonsState.expanded = [];
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
    if (commonsState.biz && !commonsState.biz.retired) loadCommonsThread(id);
  };
  document.querySelectorAll("[data-commons-biz]").forEach((item) => item.addEventListener("click", () => openBiz(item.getAttribute("data-commons-biz"))));
  document.querySelectorAll("[data-commons-down]").forEach((btn) => btn.addEventListener("click", async () => {
    try { commonsState.tree = await dp0Faces().placesTree(btn.getAttribute("data-commons-down")); commonsState.search = null; commonsState.error = null; }
    catch (error) { commonsState.error = playCleanError(error); }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  }));
  document.querySelectorAll("[data-commons-room]").forEach((btn) => btn.addEventListener("click", async () => {
    try { commonsState.room = await dp0Faces().placeRoom(btn.getAttribute("data-commons-room")); commonsState.search = null; commonsState.error = null; }
    catch (error) { commonsState.error = playCleanError(error); }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  }));
  document.getElementById("commons-bizlist")?.addEventListener("click", async () => {
    if (!commonsState.room || !commonsState.room.place) return;
    try { commonsState.search = await dp0Faces().directoryPlace(commonsState.room.place.id); commonsState.error = null; }
    catch (error) { commonsState.error = playCleanError(error); }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  });
  document.getElementById("commons-q")?.addEventListener("input", (e) => { commonsState.draftQuery = e.target.value; });
  document.getElementById("commons-search")?.addEventListener("click", async () => {
    const q = (document.getElementById("commons-q")?.value ?? commonsState.draftQuery).trim();
    commonsState.draftQuery = q;
    try { commonsState.search = await dp0Faces().directorySearch(q, null); commonsState.error = null; }
    catch (error) { commonsState.error = playCleanError(error); }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  });
  document.getElementById("commons-back")?.addEventListener("click", () => {
    if (commonsState.biz) { commonsState.biz = null; commonsState.thread = null; } else { commonsState.room = null; commonsState.search = null; }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  });
  document.getElementById("commons-comment-body")?.addEventListener("input", (e) => { commonsState.threadDraft = e.target.value; });
  document.getElementById("commons-comment-correction")?.addEventListener("change", (e) => { commonsState.threadCorrection = e.target.checked; });
  document.getElementById("commons-comment-post")?.addEventListener("click", async () => {
    const body = (document.getElementById("commons-comment-body")?.value ?? commonsState.threadDraft).trim();
    if (!body) { commonsState.threadNote = FacesLib.BUSINESS_COMMENT_EMPTY_WORDS; commonsState.threadNoteTone = "err"; bbRepaint("commons", renderCommonsFace, bindCommonsFace); return; }
    commonsState.threadDraft = body;
    try {
      await dp0Faces().businessPostComment(commonsState.biz.id, body, commonsState.threadCorrection);
      commonsState.threadDraft = ""; commonsState.threadCorrection = false;
      commonsState.threadNote = "Your comment stands."; commonsState.threadNoteTone = "ok";
      commonsState.biz = await dp0Faces().businessPage(commonsState.biz.id);
      await loadCommonsThread(commonsState.biz.id);
    } catch (error) { commonsState.threadNote = playCleanError(error); commonsState.threadNoteTone = "err"; }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  });
  document.querySelectorAll("[data-commons-flag]").forEach((btn) => btn.addEventListener("click", async () => {
    try {
      await dp0Faces().businessMarkComment(commonsState.biz.id, btn.getAttribute("data-commons-flag"), "flag");
      commonsState.threadNote = "Flagged. The Table will look at these words."; commonsState.threadNoteTone = "ok";
      await loadCommonsThread(commonsState.biz.id);
    } catch (error) { commonsState.threadNote = playCleanError(error); commonsState.threadNoteTone = "err"; }
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  }));
  document.querySelectorAll("[data-commons-expand]").forEach((btn) => btn.addEventListener("click", () => {
    commonsState.expanded = [...commonsState.expanded, btn.getAttribute("data-commons-expand")];
    bbRepaint("commons", renderCommonsFace, bindCommonsFace);
  }));
  if (FacesLib.loadGate(commonsState, !!(commonsState.tree || commonsState.room || commonsState.biz), Date.now())) loadCommonsFace();
}

/* ---------------- Library — space 9: the open stacks ---------------- */
// UI v2 (founder 2026-12-16): tens of thousands of free books, searched
// and read inside the app. The Core asks Project Gutenberg on the
// reader's behalf (core/src/books.rs); nothing opens in a browser.
const LIBRARY_TOPICS = [
  ["", "Most read"], ["adventure", "Adventure"], ["mystery", "Mystery"], ["love", "Romance"],
  ["science fiction", "Science fiction"], ["horror", "Horror"], ["children", "Children"],
  ["poetry", "Poetry"], ["history", "History"], ["philosophy", "Philosophy"], ["science", "Science"], ["humor", "Funny"],
];
const LIBRARY_CHUNK = 300; // paragraphs drawn at a time in the reader
// One paragraph of a Gutenberg text, drawn: chapter lines become
// headings, _underscored_ words italics, and the [Illustration] notes
// (pictures this plain text does not carry) are left out.
function libraryParaHtml(p, i) {
  const words = p.replace(/\[Illustration[^\]]*\]?/gi, "").trim();
  if (!words) return `<span data-p="${i}" hidden></span>`;
  const safe = escapeHtml(words).replace(/_([^_]{1,200})_/g, "<em>$1</em>");
  const heading = words.length < 80 && (/^(chapter|book|part|volume|act|scene|canto|stave)\b/i.test(words) || (/^[^a-z]+$/.test(words) && /[A-Z]{3}/.test(words)));
  return heading ? `<h2 class="lib-heading" data-p="${i}">${safe}</h2>` : `<p data-p="${i}">${safe}</p>`;
}
let libraryState = { shelf: null, loading: false, failed: false, error: null, note: "", noteTone: "",
  q: "", topic: "", page: 1, result: null, asked: "", reading: null };
const libraryCovers = new Map(); // book id -> blob URL, or "" when it has none

function libraryRecent() {
  try { return JSON.parse(localStorage.getItem("macksie.library.recent") || "[]"); } catch { return []; }
}
function libraryRemember(book) {
  const recent = libraryRecent().filter((b) => b.id !== book.id);
  recent.unshift({ id: book.id, title: book.title, authors: book.authors || [] });
  try { localStorage.setItem("macksie.library.recent", JSON.stringify(recent.slice(0, 12))); } catch { /* full */ }
}
function libraryPlace(id) {
  try { return Number(localStorage.getItem(`macksie.library.at.${id}`)) || 0; } catch { return 0; }
}
function libraryBookCard(book) {
  const by = (book.authors || []).join(", ") || "Unknown author";
  return `<button class="lib-book" data-lib-open="${book.id}" title="${escapeHtml(book.title)}">
    <span class="lib-cover" data-lib-cover="${book.id}"><span class="lib-cover-words"><b>${escapeHtml(book.title.slice(0, 80))}</b><small>${escapeHtml(by)}</small></span></span>
    <span class="lib-book-title">${escapeHtml(book.title)}</span>
    <span class="lib-book-by">${escapeHtml(by)}</span>
  </button>`;
}
/** Share to the Plaza (see frontend/src/share.js: same key). */
function shareToPlaza(item) {
  try { sessionStorage.setItem("macksie.share.pending", JSON.stringify(item)); } catch { /* storage refused */ }
  window.location.hash = "#/ward/plaza";
}
function renderLibraryReader() {
  const r = libraryState.reading;
  const size = Number(localStorage.getItem("macksie.library.size")) || 19;
  let body;
  if (r.error) body = roomErrorHtml(r.error);
  else if (!r.paras) body = `<p class="hint lib-loading">Opening the book&hellip;</p>`;
  else body = `<article class="lib-text" id="lib-text" tabindex="0" style="font-size:${size}px">${r.paras.slice(0, r.shown).map(libraryParaHtml).join("")}${r.shown < r.paras.length ? `<button class="btn secondary lib-more" id="lib-more">Keep reading</button>` : `<p class="lib-end">The end.</p>`}</article>`;
  return `<section class="lib-reader">
    <header class="lib-reader-bar">
      <button class="btn secondary" id="lib-close">${window.MacksieIcons ? window.MacksieIcons.uiIconSvg("back", 16) : ""} Library</button>
      <div class="lib-reader-title"><b>${escapeHtml(r.title)}</b><small>${escapeHtml((r.authors || []).join(", "))}</small></div>
      <div class="lib-reader-tools"><span class="lib-progress" id="lib-progress"></span>
        <button class="btn secondary" id="lib-smaller" aria-label="Smaller text">A&minus;</button>
        <button class="btn secondary" id="lib-bigger" aria-label="Bigger text">A+</button>
        <button class="btn secondary" id="lib-share">Share to Plaza</button></div>
    </header>
    ${body}
  </section>`;
}
function renderLibraryFace() {
  if (libraryState.reading) return renderLibraryReader();
  const res = libraryState.result;
  const recent = libraryRecent();
  const chips = LIBRARY_TOPICS.map(([topic, label]) =>
    `<button class="chip${!libraryState.q && libraryState.topic === topic ? " on" : ""}" data-lib-topic="${escapeHtml(topic)}">${escapeHtml(label)}</button>`).join("");
  let grid;
  if (libraryState.error && !res) grid = `${roomErrorHtml(libraryState.error)}<p><button type="button" class="btn" id="lib-retry">Try again</button></p>`;
  else if (!res) grid = `<p class="hint">Finding books&hellip;</p>`;
  else if (!res.books.length) grid = emptyStateHtml("No books matched. Try fewer words, or an author's last name.", "", "compact");
  else grid = `<div class="lib-grid">${res.books.filter((b) => b.readable).map(libraryBookCard).join("")}</div>
    <div class="lib-pager">${res.page > 1 ? `<button class="btn secondary" data-lib-page="${res.page - 1}">Previous</button>` : ""}
      <span class="hint">${res.count.toLocaleString()} books</span>
      ${res.has_next ? `<button class="btn secondary" data-lib-page="${res.page + 1}">More books</button>` : ""}</div>`;
  return `<header class="module-head"><div><h1 class="page-title">Library</h1>
      <p class="page-sub">Free books to read right here. Every one is public domain.</p></div></header>
    <form class="lib-search" id="lib-search"><input type="search" id="lib-q" aria-label="Search books" placeholder="Search by title or author" value="${escapeHtml(libraryState.q)}" />
      <button class="btn" type="submit">Search</button></form>
    <div class="chips lib-topics">${chips}</div>
    ${recent.length ? `<h2 class="section-title">Continue reading</h2><div class="lib-row">${recent.map(libraryBookCard).join("")}</div>` : ""}
    <h2 class="section-title">${libraryState.q ? `Books for &ldquo;${escapeHtml(libraryState.q)}&rdquo;` : escapeHtml((LIBRARY_TOPICS.find(([t]) => t === libraryState.topic) || ["", "Most read"])[1])}</h2>
    ${grid}
    <p class="hint lib-source">Books from Project Gutenberg. More shelves (audiobooks, films, members' own books) are on the way.</p>`;
}
async function libraryCoverFor(el) {
  const id = el.getAttribute("data-lib-cover");
  if (libraryCovers.has(id)) { const url = libraryCovers.get(id); if (url) el.style.backgroundImage = `url("${url}")`, el.classList.add("has-cover"); return; }
  libraryCovers.set(id, "");
  try {
    const resp = await fetch(`${API}/books/${encodeURIComponent(id)}/cover`);
    if (!resp.ok) return;
    const url = URL.createObjectURL(await resp.blob());
    libraryCovers.set(id, url);
    document.querySelectorAll(`[data-lib-cover="${CSS.escape(id)}"]`).forEach((c) => { c.style.backgroundImage = `url("${url}")`; c.classList.add("has-cover"); });
  } catch { /* the title card stands in for the cover */ }
}
async function loadLibraryFace() {
  const asked = `${libraryState.q}|${libraryState.topic}|${libraryState.page}`;
  if (libraryState.loading && libraryState.asked === asked) return;
  libraryState.loading = true; libraryState.asked = asked;
  try {
    const params = new URLSearchParams({ page: String(libraryState.page) });
    if (libraryState.q) params.set("q", libraryState.q);
    else if (libraryState.topic) params.set("topic", libraryState.topic);
    const resp = await fetch(`${API}/books?${params}`);
    const data = await resp.json().catch(() => null);
    if (!resp.ok) throw new Error((data && data.error) || "The Library could not be reached.");
    if (libraryState.asked !== asked) return;
    libraryState.result = data; libraryState.failed = false; libraryState.error = null;
  } catch (error) { libraryState.failed = true; libraryState.error = playCleanError(error); }
  libraryState.loading = false;
  bbRepaint("library", renderLibraryFace, bindLibraryFace);
}
async function libraryOpen(id, card) {
  libraryState.reading = { id, title: card.title, authors: card.authors, paras: null, shown: 0, error: null };
  libraryRemember({ id, title: card.title, authors: card.authors });
  bbRepaint("library", renderLibraryFace, bindLibraryFace);
  try {
    const resp = await fetch(`${API}/books/${encodeURIComponent(id)}/text`);
    if (!resp.ok) { const data = await resp.json().catch(() => null); throw new Error((data && data.error) || "This book could not be opened."); }
    const text = await resp.text();
    const paras = text.replace(/\[Illustration[^\]]{0,800}\]/gi, "").split(/\n\s*\n/).map((p) => p.replace(/\s*\n\s*/g, " ").trim()).filter(Boolean);
    if (!libraryState.reading || libraryState.reading.id !== id) return;
    const at = libraryPlace(id);
    Object.assign(libraryState.reading, { paras, shown: Math.min(paras.length, at + LIBRARY_CHUNK), at });
  } catch (error) { if (libraryState.reading) libraryState.reading.error = playCleanError(error); }
  bbRepaint("library", renderLibraryFace, bindLibraryFace);
}
function bindLibraryReader() {
  const r = libraryState.reading;
  document.getElementById("lib-close")?.addEventListener("click", () => { libraryState.reading = null; bbRepaint("library", renderLibraryFace, bindLibraryFace); });
  const resize = (step) => {
    const size = Math.max(14, Math.min(30, (Number(localStorage.getItem("macksie.library.size")) || 19) + step));
    localStorage.setItem("macksie.library.size", String(size));
    const t = document.getElementById("lib-text"); if (t) t.style.fontSize = `${size}px`;
  };
  document.getElementById("lib-smaller")?.addEventListener("click", () => resize(-1));
  document.getElementById("lib-bigger")?.addEventListener("click", () => resize(1));
  document.getElementById("lib-share")?.addEventListener("click", () => {
    const r = libraryState.reading;
    if (r) shareToPlaza({ kind: "book", url: `#/library/book/${encodeURIComponent(r.id)}`, title: r.title, note: (r.authors || []).join(", ") });
  });
  const text = document.getElementById("lib-text");
  if (!text || !r.paras) return;
  // more of the book is appended in place, never redrawn, so the
  // reader's place on the page never jumps
  const more = () => {
    if (r.shown >= r.paras.length) return;
    const from = r.shown; r.shown = Math.min(r.paras.length, r.shown + LIBRARY_CHUNK);
    const btn = document.getElementById("lib-more");
    const html = r.paras.slice(from, r.shown).map((p, i) => libraryParaHtml(p, from + i)).join("");
    if (btn) btn.insertAdjacentHTML("beforebegin", html);
    if (r.shown >= r.paras.length && btn) btn.outerHTML = `<p class="lib-end">The end.</p>`;
  };
  document.getElementById("lib-more")?.addEventListener("click", more);
  const scroller = document.scrollingElement || document.documentElement;
  if (r.at) { text.querySelector(`[data-p="${r.at}"]`)?.scrollIntoView({ block: "start" }); r.at = 0; }
  const progress = document.getElementById("lib-progress");
  let ticking = false;
  const onScroll = () => {
    if (ticking) return; ticking = true;
    requestAnimationFrame(() => {
      ticking = false;
      if (!document.getElementById("lib-text")) { window.removeEventListener("scroll", onScroll, true); return; }
      const first = Array.from(text.querySelectorAll("p[data-p], h2[data-p]")).find((p) => p.getBoundingClientRect().bottom > 90);
      if (first) {
        const i = Number(first.getAttribute("data-p"));
        try { localStorage.setItem(`macksie.library.at.${r.id}`, String(i)); } catch { /* full */ }
        if (progress) progress.textContent = `${Math.max(1, Math.round((i / r.paras.length) * 100))}%`;
      }
      const sc = text.closest(".page") || scroller;
      if (r.shown < r.paras.length && sc.scrollTop + sc.clientHeight > sc.scrollHeight - 1200) more();
    });
  };
  window.addEventListener("scroll", onScroll, true);
  onScroll();
}
function bindLibraryFace() {
  if (libraryState.reading) { bindLibraryReader(); return; }
  const want = `${libraryState.q}|${libraryState.topic}|${libraryState.page}`;
  // A failed ask is not asked again on every repaint (that looped without
  // end while the Core was away, and froze the window); "Try again" asks.
  const failedHere = libraryState.failed && libraryState.asked === want;
  if (!failedHere && (!libraryState.result || libraryState.asked !== want)) { if (!libraryState.loading || libraryState.asked !== want) loadLibraryFace(); }
  document.getElementById("lib-retry")?.addEventListener("click", () => {
    libraryState.failed = false; libraryState.asked = ""; loadLibraryFace(); bbRepaint("library", renderLibraryFace, bindLibraryFace);
  });
  document.getElementById("lib-search")?.addEventListener("submit", (event) => {
    event.preventDefault();
    libraryState.q = (document.getElementById("lib-q")?.value || "").trim();
    libraryState.page = 1; libraryState.result = null; loadLibraryFace(); bbRepaint("library", renderLibraryFace, bindLibraryFace);
  });
  document.querySelectorAll("[data-lib-topic]").forEach((chip) => chip.addEventListener("click", () => {
    libraryState.topic = chip.getAttribute("data-lib-topic") || ""; libraryState.q = ""; libraryState.page = 1; libraryState.result = null;
    loadLibraryFace(); bbRepaint("library", renderLibraryFace, bindLibraryFace);
  }));
  document.querySelectorAll("[data-lib-page]").forEach((btn) => btn.addEventListener("click", () => {
    libraryState.page = Number(btn.getAttribute("data-lib-page")) || 1; libraryState.result = null;
    loadLibraryFace(); bbRepaint("library", renderLibraryFace, bindLibraryFace);
  }));
  const cards = new Map([...(libraryState.result?.books || []), ...libraryRecent()].map((b) => [String(b.id), b]));
  document.querySelectorAll("[data-lib-open]").forEach((btn) => btn.addEventListener("click", () => {
    const id = btn.getAttribute("data-lib-open"); libraryOpen(Number(id), cards.get(id) || { title: "Book", authors: [] });
  }));
  const covers = document.querySelectorAll("[data-lib-cover]");
  if ("IntersectionObserver" in window) {
    const io = new IntersectionObserver((entries) => entries.forEach((e) => { if (e.isIntersecting) { io.unobserve(e.target); libraryCoverFor(e.target); } }), { rootMargin: "300px" });
    covers.forEach((c) => io.observe(c));
  } else covers.forEach(libraryCoverFor);
}

/* ---------------- Aerial — live TV with your own TV login ---------------- */
let aerialState = { view: null, loading: false, failed: false, error: null, note: "", noteTone: "", playing: null, playUrl: "", playFailed: false, guide: null, kind: "xtream", server: "", username: "", password: "", m3u: "" };
function renderAerialFace() {
  let body = "";
  const v = aerialState.view;
  if (!v) {
    body = bbLoading(aerialState, "Aerial");
  } else if (!v.configured) {
    body = `
      <div style="max-width:620px">
      <h2 class="section-title">Connect your TV service</h2>
      <p class="hint">If you pay for an internet TV service, enter what it gave you. Your details stay on this computer.</p>
      <label class="field"><span>What did your service give you?</span><select id="aerial-kind">
        <option value="xtream" ${aerialState.kind === "xtream" ? "selected" : ""}>A server address, username and password</option>
        <option value="m3u" ${aerialState.kind === "m3u" ? "selected" : ""}>A playlist link (M3U)</option>
      </select></label>
      ${aerialState.kind === "xtream" ? `
      <label class="field"><span>Server address</span><input type="text" id="aerial-server" value="${escapeHtml(aerialState.server)}" placeholder="http://your-provider.example" /></label>
      <label class="field"><span>Username</span><input type="text" id="aerial-username" value="${escapeHtml(aerialState.username)}" /></label>
      <label class="field"><span>Password</span><input type="password" id="aerial-password" value="${escapeHtml(aerialState.password)}" /></label>` : `
      <label class="field"><span>Playlist link</span><input type="text" id="aerial-m3u" value="${escapeHtml(aerialState.m3u)}" placeholder="http://your-provider.example/list.m3u" /></label>`}
      <div class="item-actions" style="margin-top:10px"><button class="btn primary" id="aerial-save">Connect</button></div>
      </div>`;
  } else {
    const groups = new Map();
    for (const c of v.channels) {
      const g = c.group || "Channels";
      if (!groups.has(g)) groups.set(g, []);
      groups.get(g).push(c);
    }
    const player = aerialState.playing ? `
      <h2 class="section-title">${escapeHtml(aerialState.playing.name)}</h2>
      ${aerialState.playFailed
        ? `<p class="hint">This channel would not play here. Try another channel.</p>`
        : `<video id="aerial-video" controls autoplay playsinline style="width:100%;background:#000" src="${escapeHtml(CORE_BASE + aerialState.playUrl)}"></video>`}
      ${aerialState.guide ? (aerialState.guide.listings.length
        ? `<div class="item-list">${aerialState.guide.listings.map((l, i) => `<div class="item-meta">${i === 0 ? "Now: " : "Next: "}${escapeHtml(l.title)}${l.start ? ` · ${escapeHtml(l.start)} – ${escapeHtml(l.end)}` : ""}</div>`).join("")}</div>`
        : `${emptyHintHtml(`No schedule for this channel.`)}`) : ""}` : "";
    body = `
      ${v.failed ? `<p class="hint">${escapeHtml(v.words)}</p>` : ""}
      ${player}
      ${[...groups.entries()].map(([g, channels]) => `
      <h2 class="section-title">${escapeHtml(g)}</h2>
      <div class="item-list">${channels.map((c) => `
        <div class="item" data-aerial-play="${escapeHtml(c.refId)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(c.name)}</span></div>
        </div>`).join("")}</div>`).join("") || emptyHintHtml(`Your service sent no channels.`)}`;
  }
  return bbHead("Live TV", "Your TV channels, in Macksie.", "", aerialState) + body;
}
async function loadAerialFace() {
  if (aerialState.loading) return;
  aerialState.loading = true;
  try {
    aerialState.view = await dp0Faces().aerialChannels();
    aerialState.failed = false; aerialState.error = null;
  } catch (error) { aerialState.failed = true; aerialState.error = playCleanError(error); }
  aerialState.loading = false;
  bbRepaint("aerial", renderAerialFace, bindAerialFace);
}
function bindAerialFace() {
  const kindSel = document.getElementById("aerial-kind");
  if (kindSel) kindSel.addEventListener("change", () => {
    aerialState.kind = kindSel.value;
    for (const [id, key] of [["aerial-server", "server"], ["aerial-username", "username"], ["aerial-password", "password"], ["aerial-m3u", "m3u"]]) {
      const el = document.getElementById(id);
      if (el) aerialState[key] = el.value;
    }
    bbRepaint("aerial", renderAerialFace, bindAerialFace);
  });
  const save = document.getElementById("aerial-save");
  if (save) save.addEventListener("click", async () => {
    const get = (id) => (document.getElementById(id) || {}).value || "";
    const source = aerialState.kind === "xtream"
      ? { kind: "xtream", server: get("aerial-server").trim(), username: get("aerial-username").trim(), password: get("aerial-password") }
      : { kind: "m3u", url: get("aerial-m3u").trim() };
    try {
      await dp0Faces().aerialSaveSource(source);
      aerialState.password = "";
      aerialState.view = null;
      aerialState.note = "Your TV login is saved on this computer.";
      aerialState.noteTone = "ok";
    } catch (error) {
      aerialState.note = playCleanError(error);
      aerialState.noteTone = "err";
    }
    bbRepaint("aerial", renderAerialFace, bindAerialFace);
    loadAerialFace();
  });
  document.querySelectorAll("[data-aerial-play]").forEach((el) => el.addEventListener("click", async () => {
    const refId = el.getAttribute("data-aerial-play");
    const channel = (aerialState.view ? aerialState.view.channels : []).find((c) => c.refId === refId);
    aerialState.playing = channel || { name: "Channel" };
    aerialState.playFailed = false;
    aerialState.guide = null;
    try {
      aerialState.playUrl = await dp0Faces().aerialPlay(refId);
      if (!aerialState.playUrl) aerialState.playFailed = true;
    } catch (error) { aerialState.playFailed = true; }
    bbRepaint("aerial", renderAerialFace, bindAerialFace);
    try { aerialState.guide = await dp0Faces().aerialGuide(refId); } catch (error) { aerialState.guide = { listings: [] }; }
    bbRepaint("aerial", renderAerialFace, bindAerialFace);
    const video = document.getElementById("aerial-video");
    if (video) video.addEventListener("error", () => { aerialState.playFailed = true; bbRepaint("aerial", renderAerialFace, bindAerialFace); }, { once: true });
  }));
  if (FacesLib.loadGate(aerialState, !!aerialState.view, Date.now())) loadAerialFace();
}

/* ---------------- Shops — space 15 ---------------- */
let shopsState = { list: null, shop: null, pulse: null, loading: false, failed: false, error: null, note: "", noteTone: "" };
function renderShopsFace() {
  let body = "";
  if (shopsState.shop) {
    const s = shopsState.shop;
    body = `
      <h2 class="section-title">${escapeHtml(s.sign || s.member)}</h2>
      <p class="hint">Kept by ${escapeHtml(s.member)} · ${s.open ? "Its door stands open." : "Its door is shut."}</p>
      <p class="hint">${escapeHtml(dp0Faces().PAYMENT_WORDS)}</p>
      ${s.payWords ? `<p>How ${escapeHtml(s.member)} likes to be paid, in their own words: ${escapeHtml(s.payWords)}</p>` : ""}
      <div class="item-list">${s.listings.map((l) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(l.title)}</span><span class="badge neutral">${escapeHtml(l.priceWords)}</span></div>
          ${l.words ? `<p>${escapeHtml(l.words)}</p>` : ""}
          <div class="item-meta">${escapeHtml(l.kind)}</div>
        </div>`).join("") || emptyHintHtml(`Nothing stands on this shop's shelf.`)}</div>
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="shops-back">The shops</button></div>`;
  } else if (!shopsState.list) {
    body = bbLoading(shopsState, "The shops");
  } else {
    body = `
      <div class="item-list">${shopsState.list.shops.map((s) => `
        <div class="item" data-shop-open="${escapeHtml(s.member)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(s.sign || s.member)}</span></div>
          <div class="item-meta">Kept by ${escapeHtml(s.member)} · ${s.listings.length} listing${s.listings.length === 1 ? "" : "s"}</div>
        </div>`).join("") || `${emptyStateHtml("No shop's door stands open.", "", "compact")}`}</div>
      <h2 class="section-title">Pulse</h2>
      <p class="hint">Announcements from the shops you follow, newest first, nothing boosted, nothing ranked.</p>
      ${shopsState.pulse ? `<div class="item-list">${shopsState.pulse.announcements.map((a) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(a.title)}</span></div>
          ${a.words ? `<p>${escapeHtml(a.words)}</p>` : ""}
          <div class="item-meta">${escapeHtml(a.shop)} · ${escapeHtml(FacesLib.mailDateWords(a.at))}</div>
        </div>`).join("") || emptyHintHtml(`No announcements: Pulse carries only the shops you follow.`)}</div>` : `<p class="hint">Pulse is being fetched&hellip;</p>`}`;
  }
  return bbHead("Shops", "Every member's shop, and Pulse: the announcements of the shops you follow.", "Open a shop to see its shelf. Pulse below is the announcements of the shops you follow, in the order they were spoken.", shopsState) + (shopsState.shop ? "" : `<p class="hint">${escapeHtml(dp0Faces().PAYMENT_WORDS)}</p>`) + body;
}
async function loadShopsFace() {
  if (shopsState.loading) return;
  shopsState.loading = true;
  try {
    shopsState.list = await dp0Faces().shopsList();
    try { shopsState.pulse = await dp0Faces().pulseList(); } catch (error) { shopsState.pulse = { announcements: [] }; }
    shopsState.failed = false; shopsState.error = null;
  } catch (error) { shopsState.failed = true; shopsState.error = playCleanError(error); }
  shopsState.loading = false;
  bbRepaint("shops", renderShopsFace, bindShopsFace);
}
function bindShopsFace() {
  document.querySelectorAll("[data-shop-open]").forEach((item) => item.addEventListener("click", async () => {
    try { shopsState.shop = await dp0Faces().shopPage(item.getAttribute("data-shop-open")); shopsState.error = null; }
    catch (error) { shopsState.error = playCleanError(error); }
    bbRepaint("shops", renderShopsFace, bindShopsFace);
  }));
  document.getElementById("shops-back")?.addEventListener("click", () => { shopsState.shop = null; bbRepaint("shops", renderShopsFace, bindShopsFace); });
  if (FacesLib.loadGate(shopsState, !!(shopsState.list || shopsState.shop), Date.now())) loadShopsFace();
}

/* ---------------- Meetings — space 16 ---------------- */
let meetingsState = { list: null, detail: null, lives: null, media: null, mediaFailed: false, loading: false, failed: false, error: null, note: "", noteTone: "", draftName: "", draftMembers: "", draftBody: "" };
function renderMeetingsFace() {
  let body = "";
  if (meetingsState.detail) {
    const d = meetingsState.detail;
    body = `
      <h2 class="section-title">${escapeHtml(d.name)}</h2>
      <p class="hint">Host: ${escapeHtml(d.host)} · ${escapeHtml(d.stateWords)} · Holds ${d.cap}${d.present != null ? ` · ${d.present} present` : ""}${d.sealed ? " · Sealed" : ""}</p>
      <p class="hint">In this room: ${d.members.map(escapeHtml).join(", ")}</p>
      <p class="hint">${escapeHtml(FacesLib.MEETINGS_JOIN_WORDS)}</p>
      <div class="item-list">${(d.posts || []).map((p) => `
        <div class="item"><div class="item-title"><span>${escapeHtml(String(p.author || ""))}</span></div>
        <p style="white-space:pre-wrap">${escapeHtml(String(p.body || ""))}</p></div>`).join("") || emptyHintHtml(`No words stand in this meeting yet.`)}</div>
      <label class="field"><span>Say something to the meeting</span><textarea id="meet-body" rows="3">${escapeHtml(meetingsState.draftBody)}</textarea></label>
      <div class="item-actions" style="margin-top:10px">
        <button class="btn" id="meet-post">Speak</button>
        <button class="btn" id="meet-back">The meetings</button>
      </div>`;
  } else if (!meetingsState.list) {
    body = bbLoading(meetingsState, "The meetings");
  } else {
    body = `
      <div class="item-list">${meetingsState.list.rooms.map((r) => `
        <div class="item" data-meet-open="${escapeHtml(r.id)}" style="cursor:pointer">
          <div class="item-title"><span>${escapeHtml(r.name)}</span><span class="badge neutral">${escapeHtml(r.stateWords)}</span></div>
          <div class="item-meta">Host ${escapeHtml(r.host)} · ${r.members.length} in the room${r.present != null ? ` · ${r.present} present` : ""}</div>
        </div>`).join("") || `${emptyStateHtml("No meetings stand for you.", "", "compact")}`}</div>
      <h2 class="section-title">Stand a meeting</h2>
      <label class="field"><span>Its name</span><input type="text" id="meet-name" value="${escapeHtml(meetingsState.draftName)}" /></label>
      <label class="field"><span>Members, one name per line</span><textarea id="meet-members" rows="3">${escapeHtml(meetingsState.draftMembers)}</textarea></label>
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="meet-create">Stand the meeting</button></div>
      <h2 class="section-title">Lives</h2>
      ${meetingsState.lives ? `<div class="item-list">${meetingsState.lives.lives.map((l) => `
        <div class="item"><div class="item-title"><span>${escapeHtml(l.title)}</span><span class="badge ${l.onAir ? "warn" : "neutral"}">${escapeHtml(l.stateWords)}</span></div>
        <div class="item-meta">Host ${escapeHtml(l.host)}${l.watchers != null ? ` · ${l.watchers} watching` : ""}</div></div>`).join("") || emptyHintHtml(`No lives stand.`)}</div>` : `<p class="hint">The lives are being fetched&hellip;</p>`}
      <p class="hint">${escapeHtml(FacesLib.MEETINGS_JOIN_WORDS)}</p>`;
  }
  const mediaLine = meetingsState.mediaFailed
    ? `<p class="hint">The media server's standing could not be checked just now.</p>`
    : meetingsState.media
      ? `<p class="hint">${escapeHtml(meetingsState.media.words)}${meetingsState.media.relayWords ? ` ${escapeHtml(meetingsState.media.relayWords)}` : ""}</p>`
      : "";
  return bbHead("Meetings", "Gatherings: rooms of many, and lives. A meeting is never recorded.", "Your meetings and their words stand here; a meeting can be stood up below. Going live and joining a call happen where the call itself can stand.", meetingsState) + mediaLine + body;
}
async function loadMeetingsFace() {
  if (meetingsState.loading) return;
  meetingsState.loading = true;
  try {
    meetingsState.list = await dp0Faces().meetingsList();
    try { meetingsState.media = await dp0Faces().meetingsMedia(); meetingsState.mediaFailed = false; } catch (error) { meetingsState.media = null; meetingsState.mediaFailed = true; }
    try { meetingsState.lives = await dp0Faces().livesList(); } catch (error) { meetingsState.lives = { lives: [] }; }
    meetingsState.failed = false; meetingsState.error = null;
  } catch (error) { meetingsState.failed = true; meetingsState.error = playCleanError(error); }
  meetingsState.loading = false;
  bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace);
}
function bindMeetingsFace() {
  document.querySelectorAll("[data-meet-open]").forEach((item) => item.addEventListener("click", async () => {
    try { meetingsState.detail = await dp0Faces().meetingDetail(item.getAttribute("data-meet-open")); meetingsState.error = null; }
    catch (error) { meetingsState.error = playCleanError(error); }
    bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace);
  }));
  document.getElementById("meet-back")?.addEventListener("click", () => { meetingsState.detail = null; bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace); loadMeetingsFace(); });
  document.getElementById("meet-body")?.addEventListener("input", (e) => { meetingsState.draftBody = e.target.value; });
  document.getElementById("meet-post")?.addEventListener("click", async () => {
    const text = (document.getElementById("meet-body")?.value ?? meetingsState.draftBody).trim();
    if (!text) { meetingsState.note = "Write something to the meeting first: the box is empty."; meetingsState.noteTone = "err"; bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace); return; }
    if (!meetingsState.detail) return;
    meetingsState.draftBody = text;
    try { meetingsState.detail = await dp0Faces().meetingPost(meetingsState.detail.id, text); meetingsState.draftBody = ""; meetingsState.error = null; }
    catch (error) { meetingsState.note = playCleanError(error); meetingsState.noteTone = "err"; }
    bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace);
  });
  document.getElementById("meet-name")?.addEventListener("input", (e) => { meetingsState.draftName = e.target.value; });
  document.getElementById("meet-members")?.addEventListener("input", (e) => { meetingsState.draftMembers = e.target.value; });
  document.getElementById("meet-create")?.addEventListener("click", async () => {
    const name = (document.getElementById("meet-name")?.value ?? meetingsState.draftName).trim();
    if (!name) { meetingsState.note = "Give the meeting a name first: the name box is empty."; meetingsState.noteTone = "err"; bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace); return; }
    meetingsState.draftName = name;
    const members = (document.getElementById("meet-members")?.value ?? "").split("\n").map((s) => s.trim()).filter(Boolean);
    try {
      await dp0Faces().meetingCreate(name, members, null);
      meetingsState.draftName = ""; meetingsState.draftMembers = ""; meetingsState.note = "The meeting stands."; meetingsState.noteTone = "ok"; meetingsState.error = null;
      meetingsState.list = null;
    } catch (error) { meetingsState.note = playCleanError(error); meetingsState.noteTone = "err"; }
    bbRepaint("meetings", renderMeetingsFace, bindMeetingsFace); loadMeetingsFace();
  });
  if (FacesLib.loadGate(meetingsState, !!(meetingsState.list || meetingsState.detail), Date.now())) loadMeetingsFace();
}

/* ---------------- Workbench — space 18 ---------------- */
let workState = { list: null, mine: null, papers: null, houses: null, loading: false, failed: false, error: null, note: "", noteTone: "", draftKind: "skill", draftTitle: "", draftBody: "", draftPrice: "", draftWhere: "", draftWhen: "", threadPanels: {} };
function renderWorkbenchFace() {
  let body = "";
  if (!workState.list) {
    body = bbLoading(workState, "Workbench");
  } else {
    body = `
      <h2 class="section-title">Work: the board</h2>
      <div class="item-list">${workState.list.posts.map((p) => `
        <div class="item">
          <div class="item-title"><span>${escapeHtml(p.title)}</span><span class="badge neutral">${escapeHtml(p.state)}</span></div>
          ${p.body ? `<p>${escapeHtml(p.body)}</p>` : ""}
          <div class="item-meta">${escapeHtml(p.kind)} · by ${escapeHtml(p.author)}${p.price ? ` · ${escapeHtml(p.price)}` : ""}${p.houseName ? ` · under ${escapeHtml(p.houseName)}` : ""}</div>
          <div class="item-actions">
            ${p.state === "open" ? `<button class="btn small" data-work-take="${escapeHtml(p.id)}">Take this work</button>` : ""}
            <button class="btn small" data-thread-open="work:${escapeHtml(p.id)}" data-surface="work" data-first="${escapeHtml(p.id)}" data-second="">Comments</button>
          </div>
          ${threadPanelHtml(workState.threadPanels[`work:${p.id}`], `work:${p.id}`, "work", p.id, "")}
        </div>`).join("") || emptyHintHtml(`No work stands on the board.`)}</div>
      <h2 class="section-title">Post work</h2>
      <label class="field"><span>Kind: a need, a skill, or a shift</span><input type="text" id="work-kind" value="${escapeHtml(workState.draftKind)}" /></label>
      <label class="field"><span>Title</span><input type="text" id="work-title" value="${escapeHtml(workState.draftTitle)}" /></label>
      <label class="field"><span>The work, in words</span><textarea id="work-body" rows="3">${escapeHtml(workState.draftBody)}</textarea></label>
      <label class="field"><span>Price, in words</span><input type="text" id="work-price" value="${escapeHtml(workState.draftPrice)}" /></label>
      <label class="field"><span>Where</span><input type="text" id="work-where" value="${escapeHtml(workState.draftWhere)}" /></label>
      <label class="field"><span>When</span><input type="text" id="work-when" value="${escapeHtml(workState.draftWhen)}" /></label>
      <div class="item-actions" style="margin-top:10px"><button class="btn" id="work-post">Post the work</button></div>
      <h2 class="section-title">Your work and records</h2>
      ${workState.mine ? `
        <div class="item-list">${workState.mine.posts.map((p) => `
          <div class="item"><div class="item-title"><span>${escapeHtml(p.title)}</span><span class="badge neutral">${escapeHtml(p.state)}</span></div>
          <div class="item-actions">
            ${p.state !== "closed" ? `<button class="btn small" data-work-withdraw="${escapeHtml(p.id)}">Withdraw</button>` : ""}
            <button class="btn small" data-thread-open="work:${escapeHtml(p.id)}" data-surface="work" data-first="${escapeHtml(p.id)}" data-second="">Comments</button>
          </div>
          ${threadPanelHtml(workState.threadPanels[`work:${p.id}`], `work:${p.id}`, "work", p.id, "")}
          </div>`).join("") || `<p class="hint">You have posted no work.</p>`}</div>
        ${workState.mine.records.length ? `<p class="hint">Records of finished work: ${workState.mine.records.map((r) => escapeHtml(r.title)).join(", ")}</p>` : emptyHintHtml(`No finished-work records yet.`)}` : `<p class="hint">Your work is being fetched&hellip;</p>`}
      <h2 class="section-title">Papers</h2>
      ${workState.papers ? `<div class="item-list">${workState.papers.papers.map((p) => `
        <div class="item"><div class="item-title"><span>${escapeHtml(p.title)}</span>${p.signed ? `<span class="badge neutral">Signed</span>` : ""}</div>
        <div class="item-meta">${escapeHtml(p.kind)} · ${escapeHtml(p.owner)}${p.other ? ` with ${escapeHtml(p.other)}` : ""}</div></div>`).join("") || emptyHintHtml(`No papers rest here.`)}</div>` : `<p class="hint">The papers are being fetched&hellip;</p>`}
      <h2 class="section-title">Houses</h2>
      ${workState.houses ? `<div class="item-list">${workState.houses.houses.map((h) => `
        <div class="item"><div class="item-title"><span>${escapeHtml(h.name)}</span></div>
        <div class="item-meta">Kept by ${escapeHtml(h.owner)}${h.hands.length ? ` · hands: ${h.hands.map(escapeHtml).join(", ")}` : ""}</div></div>`).join("") || emptyHintHtml(`No houses stand.`)}</div>` : `<p class="hint">The houses are being fetched&hellip;</p>`}`;
  }
  return bbHead("Workbench", "The member's own makings: Work, Papers and Houses in one room.", "Work is posted and taken here, papers rest here, and houses stand here: the same three the phone draws from this space.", workState) + body;
}
async function loadWorkbenchFace() {
  if (workState.loading) return;
  workState.loading = true;
  try {
    workState.list = await dp0Faces().workList();
    try { workState.mine = await dp0Faces().workMine(); } catch (error) { workState.mine = { posts: [], records: [] }; }
    try { workState.papers = await dp0Faces().papersList(); } catch (error) { workState.papers = { papers: [] }; }
    try { workState.houses = await dp0Faces().housesList(); } catch (error) { workState.houses = { houses: [] }; }
    workState.failed = false; workState.error = null;
  } catch (error) { workState.failed = true; workState.error = playCleanError(error); }
  workState.loading = false;
  bbRepaint("workbench", renderWorkbenchFace, bindWorkbenchFace);
}
function bindWorkbenchFace() {
  const keep = () => {
    workState.draftKind = document.getElementById("work-kind")?.value ?? workState.draftKind;
    workState.draftTitle = document.getElementById("work-title")?.value ?? workState.draftTitle;
    workState.draftBody = document.getElementById("work-body")?.value ?? workState.draftBody;
    workState.draftPrice = document.getElementById("work-price")?.value ?? workState.draftPrice;
    workState.draftWhere = document.getElementById("work-where")?.value ?? workState.draftWhere;
    workState.draftWhen = document.getElementById("work-when")?.value ?? workState.draftWhen;
  };
  ["work-kind", "work-title", "work-body", "work-price", "work-where", "work-when"].forEach((id) => document.getElementById(id)?.addEventListener("input", keep));
  document.getElementById("work-post")?.addEventListener("click", async () => {
    keep();
    if (!workState.draftTitle.trim()) { workState.note = "Give the work a title first: the Title box is empty."; workState.noteTone = "err"; bbRepaint("workbench", renderWorkbenchFace, bindWorkbenchFace); return; }
    try {
      await dp0Faces().workCreate(workState.draftKind.trim(), workState.draftTitle.trim(), workState.draftBody, workState.draftPrice, workState.draftWhere, workState.draftWhen);
      workState.draftTitle = ""; workState.draftBody = ""; workState.draftPrice = ""; workState.draftWhere = ""; workState.draftWhen = "";
      workState.note = "Posted. The work stands on the board."; workState.noteTone = "ok"; workState.error = null; workState.list = null;
    } catch (error) { workState.note = playCleanError(error); workState.noteTone = "err"; }
    bbRepaint("workbench", renderWorkbenchFace, bindWorkbenchFace); loadWorkbenchFace();
  });
  document.querySelectorAll("[data-work-take]").forEach((btn) => btn.addEventListener("click", async () => {
    try { await dp0Faces().workTake(btn.getAttribute("data-work-take")); workState.note = "Taken: the work is yours to do."; workState.noteTone = "ok"; workState.list = null; }
    catch (error) { workState.note = playCleanError(error); workState.noteTone = "err"; }
    bbRepaint("workbench", renderWorkbenchFace, bindWorkbenchFace); loadWorkbenchFace();
  }));
  document.querySelectorAll("[data-work-withdraw]").forEach((btn) => btn.addEventListener("click", async () => {
    try { await dp0Faces().workWithdraw(btn.getAttribute("data-work-withdraw")); workState.note = "Withdrawn."; workState.noteTone = "ok"; workState.list = null; }
    catch (error) { workState.note = playCleanError(error); workState.noteTone = "err"; }
    bbRepaint("workbench", renderWorkbenchFace, bindWorkbenchFace); loadWorkbenchFace();
  }));
  bindThreadPanels((key) => { if (!workState.threadPanels[key]) workState.threadPanels[key] = threadPanelState(); return workState.threadPanels[key]; }, () => bbRepaint("workbench", renderWorkbenchFace, bindWorkbenchFace));
  if (FacesLib.loadGate(workState, !!workState.list, Date.now())) loadWorkbenchFace();
}

/* ---------------- The Fair — space 21 ---------------- */
let fairState = { storage: null, compute: null, mine: null, loading: false, failed: false, error: null, note: "", noteTone: "" };
function renderFairFace() {
  let body = "";
  if (!fairState.storage) {
    body = bbLoading(fairState, "Fair");
  } else {
    body = `
      <p class="hint">${escapeHtml(FacesLib.FAIR_SEALED_WORDS)}</p>
      <h2 class="section-title">Storage offered</h2>
      <div class="item-list">${fairState.storage.offers.map((o) => `
        <div class="item"><div class="item-title"><span>${escapeHtml(o.member)}</span></div>
        <div class="item-meta">${o.gibFree} of ${o.gibOffered} GiB free · ${escapeHtml(o.price)} · trickle ${o.trickleGibDay} GiB a day · at least ${o.minMonths} months</div></div>`).join("") || emptyHintHtml(`No storage stands offered.`)}</div>
      <h2 class="section-title">Compute offered</h2>
      <div class="item-list">${(fairState.compute ? fairState.compute.offers : []).map((o) => `
        <div class="item"><div class="item-title"><span>${escapeHtml(o.member)}</span><span class="badge neutral">${escapeHtml(o.klass)}</span></div>
        <div class="item-meta">${escapeHtml(o.cpu)} · ${o.cores} cores${o.gpu ? ` · ${escapeHtml(o.gpu)}` : ""} · ${escapeHtml(o.price)} · ${escapeHtml(o.windowWords)}</div></div>`).join("") || emptyHintHtml(`No compute stands offered.`)}</div>
      <h2 class="section-title">Your part in the Fair</h2>
      ${fairState.mine ? `
        ${fairState.mine.contracts.map((c) => `<div class="item"><div class="item-title"><span>Storage contract</span><span class="badge neutral">${escapeHtml(c.state)}</span></div>
          <div class="item-meta">${escapeHtml(c.buyer)} holds with ${escapeHtml(c.holder)} · ${c.gib} GiB · ${escapeHtml(c.price)} · ${c.months} months</div></div>`).join("")}
        ${fairState.mine.jobs.map((j) => `<div class="item"><div class="item-title"><span>Compute job</span><span class="badge neutral">${escapeHtml(j.state)}</span></div>
          <div class="item-meta">${escapeHtml(j.buyer)} with ${escapeHtml(j.seller)} · ${escapeHtml(j.klass)} · ${escapeHtml(j.privacy)}</div></div>`).join("")}
        ${fairState.mine.contracts.length === 0 && fairState.mine.jobs.length === 0 ? `<p class="hint">You hold no contracts and no jobs at the Fair.</p>` : ""}` : `<p class="hint">Your part is being fetched&hellip;</p>`}`;
  }
  return bbHead("Fair", "The market of storage and compute: members sell room and machine-time to members, in the open.", "Browse what stands offered, and see your own contracts and jobs as the Core speaks of them.", fairState) + body;
}
async function loadFairFace() {
  if (fairState.loading) return;
  fairState.loading = true;
  try {
    fairState.storage = await dp0Faces().fairStorageOffers();
    try { fairState.compute = await dp0Faces().fairComputeOffers(); } catch (error) { fairState.compute = { offers: [] }; }
    try { fairState.mine = await dp0Faces().fairMine(); } catch (error) { fairState.mine = { contracts: [], jobs: [] }; }
    fairState.failed = false; fairState.error = null;
  } catch (error) { fairState.failed = true; fairState.error = playCleanError(error); }
  fairState.loading = false;
  bbRepaint("fair", renderFairFace, bindFairFace);
}
function bindFairFace() {
  if (FacesLib.loadGate(fairState, !!fairState.storage, Date.now())) loadFairFace();
}

/* ---------------- The Wall — space 31 ---------------- */
let wallState = { shelf: null, loading: false, failed: false, error: null, note: "", noteTone: "" };
function renderWallFace() {
  let body = "";
  if (!wallState.shelf) {
    body = bbLoading(wallState, "Wall");
  } else {
    body = `<div class="item-list">${wallState.shelf.kits.map((k) => `
      <div class="item">
        <div class="item-title"><span>${escapeHtml(k.name)}</span><span class="badge ${k.installed ? "warn" : "neutral"}">${k.installed ? "On your shelf" : "On the Wall"}</span></div>
        <div class="item-meta">${escapeHtml(k.oneWord)} · version ${escapeHtml(k.version)} · by ${escapeHtml(k.maker)}${k.price ? ` · ${escapeHtml(k.price)}` : ""}</div>
        ${k.tierWords ? `<div class="item-meta">Trust: ${escapeHtml(k.tierWords)}</div>` : ""}
        ${(() => { const src = dp0Faces().kitSourceWords(k); return `<div class="item-meta" title="${escapeHtml(src.title)}">${escapeHtml(src.text)}</div>`; })()}
        <div class="item-meta">${escapeHtml(dp0Faces().KIT_SOURCE_HONESTY)}</div>
        <div class="item-meta">${k.hang ? `Hung in space ${escapeHtml(String(k.hang.space != null ? k.hang.space : k.hang))}.` : "Not hung in any space."}</div>
        <div class="item-actions">
          ${k.installed ? `<button class="btn small" data-wall-remove="${escapeHtml(k.id)}">Give it back</button>` : `<button class="btn small" data-wall-install="${escapeHtml(k.id)}">Take it down</button>`}
        </div>
      </div>`).join("") || `${emptyStateHtml("No kits stand on the Wall.", "", "compact")}`}</div>`;
  }
  return bbHead("Wall", "The Kit Wall: take a kit down, hang it in a space, give it back.", "Every kit on the Wall stands here with its trust tier in words. Taking a kit down puts it on your shelf; giving it back takes it off.", wallState) + body;
}
async function loadWallFace() {
  if (wallState.loading) return;
  wallState.loading = true;
  try { await ensureArrangementLoaded(); wallState.shelf = await dp0Faces().wallShelf(FacesLib.hangMapFromArrangement(window.__MACKSIE_LAYOUT__ || null)); wallState.failed = false; wallState.error = null; }
  catch (error) { wallState.failed = true; wallState.error = playCleanError(error); }
  wallState.loading = false;
  bbRepaint("wall", renderWallFace, bindWallFace);
}
function bindWallFace() {
  document.querySelectorAll("[data-wall-install]").forEach((btn) => btn.addEventListener("click", async () => {
    try { await dp0Faces().wallInstall(btn.getAttribute("data-wall-install")); wallState.note = "Taken down: the kit stands on your shelf."; wallState.noteTone = "ok"; wallState.shelf = null; }
    catch (error) { wallState.note = playCleanError(error); wallState.noteTone = "err"; }
    bbRepaint("wall", renderWallFace, bindWallFace); loadWallFace();
  }));
  document.querySelectorAll("[data-wall-remove]").forEach((btn) => btn.addEventListener("click", async () => {
    try { await dp0Faces().wallRemove(btn.getAttribute("data-wall-remove")); wallState.note = "Given back."; wallState.noteTone = "ok"; wallState.shelf = null; }
    catch (error) { wallState.note = playCleanError(error); wallState.noteTone = "err"; }
    bbRepaint("wall", renderWallFace, bindWallFace); loadWallFace();
  }));
  if (FacesLib.loadGate(wallState, !!wallState.shelf, Date.now())) loadWallFace();
}

/* ---------------- Search — one box for the whole butterfly ----------------
 *
 * Modules Plan Wave 2: one search across MODULES (the resolved
 * spaces and their hung kits), APPS (this computer's launcher
 * enumeration), PEOPLE (the house's Kin list) and FILES (the
 * member's own files shelf). The pure heart is unifiedSearch in
 * faces.js: a plain name match, alphabetical inside each group,
 * no ranking, no guessing. A source that cannot answer stands
 * as that group's error, in words — never a fake empty. Apps
 * open through the shell's launcher, exactly as All-Apps opens
 * them; everything else is a door to its own face.
 */
let searchState = { query: "", sources: null, loading: false, failed: false, error: null, note: "", noteTone: "" };

function renderSearchFace() {
  let body = "";
  if (!searchState.sources) {
    body = bbLoading(searchState, "The search lists");
  } else {
    const found = FacesLib.unifiedSearch(searchState.sources, searchState.query);
    body = found.groups.map((group) => {
      const items = group.error
        ? `<p class="hint">${escapeHtml(group.error)}</p>`
        : group.items.length === 0
          ? emptyHintHtml(searchState.query ? `Nothing under ${escapeHtml(group.kind)} matches that name.` : `Type a name above: ${escapeHtml(group.kind)} are searched by name.`)
          : `<div class="item-list">${group.items.map((item) => `
            <div class="item"><div class="item-title"><span>${escapeHtml(item.label)}</span></div>
            <div class="item-meta">${escapeHtml(item.detail)}</div>
            <div class="item-actions">${item.path ? `<button class="btn small" data-search-app="${escapeHtml(item.path)}" data-search-app-name="${escapeHtml(item.label)}">Open this app</button>` : item.route ? `<a class="btn small" href="${escapeHtml(item.route)}">Open</a>` : ""}</div></div>`).join("")}</div>`;
      return `<h2 class="section-title">${escapeHtml(group.kind)}</h2>${items}`;
    }).join("");
  }
  return bbHead("Search", "Find a space, an app, a person or a file.", "Results are grouped and listed A to Z. Nothing is ranked.", searchState)
    + `<label class="module-search"><span>SEARCH BY NAME</span><input id="search-box" type="search" autocomplete="off" placeholder="Type a name" value="${escapeHtml(searchState.query)}" /></label>`
    + body;
}

async function loadSearchFace() {
  if (searchState.loading) return;
  searchState.loading = true;
  const sources = { modules: resolvedSpaces(), errors: {} };
  try {
    const viaShell = dp0Invoke("launcher_apps", {});
    if (viaShell) sources.apps = FacesLib.launcherAppsView(await viaShell).apps;
    else sources.errors.apps = "Apps can only be read inside the desktop shell, so apps are not searched here.";
  } catch (error) { sources.errors.apps = `The apps on this computer could not be read: ${playCleanError(error)}`; }
  const rawPeople = Array.isArray(state.kinPeople) ? state.kinPeople : (state.kinPeople && state.kinPeople.people) || null;
  if (rawPeople) sources.people = FacesLib.kinPeopleView({ people: rawPeople }).people;
  else sources.errors.people = "Your house's people list has not loaded yet, so people are not searched yet.";
  try {
    const list = await dp0Faces().libraryFiles("");
    sources.files = list.items.map((item) => ({ name: item.name, isFolder: item.isFolder }));
  } catch (error) {
    // Files belong to this computer's owner; for anyone else they are
    // simply not part of the search, which is not an error.
    const words = playCleanError(error);
    if (!/owner|sign in|not accepted/i.test(words)) sources.errors.files = `Your files could not be searched: ${words}`;
  }
  searchState.sources = sources;
  searchState.failed = false; searchState.error = null;
  searchState.loading = false;
  bbRepaint("search", renderSearchFace, bindSearchFace);
}

function bindSearchFace() {
  const box = document.getElementById("search-box");
  box?.addEventListener("input", () => {
    searchState.query = box.value;
    const el = document.getElementById("page");
    if (el) {
      el.innerHTML = renderSearchFace();
      bindSearchFace();
      const again = document.getElementById("search-box");
      if (again) { again.focus(); again.setSelectionRange(again.value.length, again.value.length); }
      dp0AfterRender("search");
    }
  });
  document.querySelectorAll("[data-search-app]").forEach((btn) => btn.addEventListener("click", () => {
    launchAllApp(btn.getAttribute("data-search-app"), btn.getAttribute("data-search-app-name"));
  }));
  if (FacesLib.loadGate(searchState, !!searchState.sources, Date.now())) loadSearchFace();
  else if (box && !searchState.query) box.focus();
}

/* ---------------- The module picker — the first run ----------------
 *
 * Modules Plan Wave 2: a new member meets the picker ONCE.
 * Begin blank and pick your rooms, take the house set in one
 * tap, or skip and arrange later (the house set stands
 * meanwhile). Every answer rides the arrangement file itself
 * as `picked` (the faces.js hearts pickerBlankArrangement /
 * pickerHouseArrangement), so the answer syncs with the
 * arrangement and the picker never asks twice. The frame
 * always stands: Talk, the Table, the Wall and Files, and
 * Dù's post and the Centre, which are never rooms to pick.
 */
let pickerState = { arrangement: null, chosen: null, loading: false, failed: false, error: null, note: "", noteTone: "", done: false };

function pickerPickableSpaces() {
  return FacesLib.SPACES.filter((space) => space.n !== 22 && space.n !== 33 && !FacesLib.PICKER_FRAME_SPACES.includes(space.n));
}

function pickerChosenSet() {
  if (!pickerState.chosen) {
    pickerState.chosen = new Set(pickerPickableSpaces().map((space) => space.n));
  }
  return pickerState.chosen;
}

function renderPickerFace() {
  let body = "";
  if (!pickerState.arrangement) {
    body = bbLoading(pickerState, "Your butterfly");
  } else if (pickerState.done) {
    body = `<div class="item"><div class="item-title"><span>Your butterfly stands</span></div><div class="item-meta">Your answer is saved in your arrangement, and it travels with it to your other devices. The Arrange door changes any of it, whenever you like.</div><div class="item-actions"><a class="btn small" href="#/">Go home</a><a class="btn small" href="#/arrange">Arrange my butterfly</a></div></div>`;
  } else if (!FacesLib.pickerNeeded(pickerState.arrangement)) {
    body = `<div class="item"><div class="item-title"><span>You have already picked</span></div><div class="item-meta">Your butterfly already stands the way you chose. The Arrange door changes any of it, whenever you like.</div><div class="item-actions"><a class="btn small" href="#/arrange">Arrange my butterfly</a><a class="btn small" href="#/">Go home</a></div></div>`;
  } else {
    const chosen = pickerChosenSet();
    const rows = pickerPickableSpaces().map((space) => `
      <div class="item"><div class="item-title"><span>${escapeHtml(String(space.n).padStart(2, "0"))} · ${escapeHtml(space.name)}</span><span class="badge ${chosen.has(space.n) ? "ok" : "neutral"}">${chosen.has(space.n) ? "Standing" : "Quiet"}</span></div>
      <div class="item-meta">${escapeHtml(space.line)}</div>
      <div class="item-actions"><button class="btn small" data-picker-toggle="${space.n}">${chosen.has(space.n) ? "Quiet this room" : "Stand this room"}</button></div></div>`).join("");
    body = `<div class="item"><div class="item-title"><span>Always standing</span></div><div class="item-meta">${escapeHtml(FacesLib.PICKER_FRAME_WORDS)}</div></div>
      <div class="item-list">${rows}</div>
      <div class="item"><div class="item-actions">
        <button class="btn small" data-picker-begin="1">Begin with these picks</button>
        <button class="btn small" data-picker-house="1">Take the house set</button>
        <button class="btn small" data-picker-skip="1">Skip for now: arrange later</button>
      </div><div class="item-meta">Begin with these picks stands the rooms you left standing and quiets the rest, nothing is removed, and a quiet room still opens. Take the house set stands every room as the house sets it. Skip keeps the house set standing; the picker will not ask again, and the Arrange door changes any of it whenever you like.</div></div>`;
  }
  return bbHead("Pick your rooms", "The first run: choose what stands on your butterfly.", FacesLib.PICKER_INTRO, pickerState) + body;
}

async function loadPickerFace() {
  if (pickerState.loading) return;
  pickerState.loading = true;
  try {
    pickerState.arrangement = await dp0Faces().arrangementRead();
    pickerState.failed = false; pickerState.error = null;
  } catch (error) { pickerState.failed = true; pickerState.error = playCleanError(error); }
  pickerState.loading = false;
  bbRepaint("picker", renderPickerFace, bindPickerFace);
}

async function pickerWrite(next, noteWords) {
  try {
    // Wave 3: a picker's answer rewrites the shared
    // arrangement whole — any per-device copies standing in
    // it ride through untouched, as they do in every
    // whole-file write the faces shape.
    if (pickerState.arrangement && pickerState.arrangement.devices) next.devices = pickerState.arrangement.devices;
    const saved = await dp0Faces().arrangementWrite(next);
    pickerState.arrangement = saved;
    window.__MACKSIE_LAYOUT__ = saved;
    // And this desk still draws its own effective truth
    // when it keeps a copy of its own.
    try {
      const desk = await dp0Faces().arrangementDeskRead();
      deskArrangement = desk;
      window.__MACKSIE_LAYOUT__ = desk.effective;
    } catch (error) { /* the shared answer stands */ }
    arrangementLoaded = true;
    pickerState.done = true;
    pickerState.note = noteWords; pickerState.noteTone = "ok";
  } catch (error) {
    pickerState.note = playCleanError(error); pickerState.noteTone = "err";
  }
  bbRepaint("picker", renderPickerFace, bindPickerFace);
}

function bindPickerFace() {
  document.querySelectorAll("[data-picker-toggle]").forEach((btn) => btn.addEventListener("click", () => {
    const n = Number(btn.getAttribute("data-picker-toggle"));
    const chosen = pickerChosenSet();
    if (chosen.has(n)) chosen.delete(n); else chosen.add(n);
    bbRepaint("picker", renderPickerFace, bindPickerFace);
  }));
  document.querySelectorAll("[data-picker-begin]").forEach((btn) => btn.addEventListener("click", () => {
    pickerWrite(FacesLib.pickerBlankArrangement([...pickerChosenSet()]), "Your picks stand: the rooms you chose are standing, the rest sit quiet.");
  }));
  document.querySelectorAll("[data-picker-house]").forEach((btn) => btn.addEventListener("click", () => {
    pickerWrite(FacesLib.pickerHouseArrangement(), "The house set stands: every room as the house sets it.");
  }));
  document.querySelectorAll("[data-picker-skip]").forEach((btn) => btn.addEventListener("click", () => {
    pickerWrite(FacesLib.pickerHouseArrangement(), "Skipped: the house set stands meanwhile, and the Arrange door is there whenever you like.");
  }));
  if (FacesLib.loadGate(pickerState, !!pickerState.arrangement, Date.now())) loadPickerFace();
}

/* ---------------- Arrange my butterfly — the tinker drawer ----------------
 *
 * Modules Plan Wave 1: one labelled door, off the everyday
 * screens. Pick a space; hang a kit from your Wall shelf or
 * give the hung kit back; quiet or unquiet; pin or unpin.
 * Every change writes the whole layout file through the
 * Core's arrangement road (the Core validates the whole file
 * and refuses a bad write whole — its sentence stands here
 * when it refuses). Undo is an in-session stack of the earlier
 * arrangements, written back whole; Reset restores the house
 * set through the Core's reset road. No counts, no follows,
 * no rotation — the stack in a space turns only by hand.
 *
 * Wave 3: the This desk section at the top — this desk may
 * keep its OWN copy of the butterfly (the plan's opt-in
 * per-device copies). While a copy stands, every act here
 * edits the copy (arrangeSaveTruth routes the write to the
 * device road, as differences from the shared truth) and
 * the standing line says so; while none stands, the acts
 * edit the shared arrangement, as they always have.
 */
const ARRANGE_FRAME = { 1: "Talk", 13: "the Table: the house's safety court", 31: "the Wall itself", 32: "Files: sync and backup" };
let arrangeState = { arrangement: null, desk: null, shelf: null, groupings: null, selected: 23, undo: [], loading: false, failed: false, error: null, note: "", noteTone: "", confirmReset: false, confirmGroupingRemove: null, confirmDeskDrop: false };

function arrangeEntry(n) {
  return FacesLib.arrangementEntry(arrangeState.arrangement || FacesLib.defaultArrangement(), n);
}

function renderArrangeFace() {
  let body = "";
  if (!arrangeState.arrangement) {
    body = bbLoading(arrangeState, "Arrange my butterfly");
  } else {
    const resolved = resolvedSpaces();
    const rows = resolved.map((space) => {
      const entry = arrangeEntry(space.n);
      const status = space.n === 22 || space.n === 33
        ? "Never arranged: this space stands as it is."
        : entry.kit
          ? `Hangs here: ${(window.__MACKSIE_KITS__ || {})[entry.kit]?.name || entry.kit} · home room behind it${entry.quiet ? " · quiet" : ""}${entry.pinned ? " · pinned" : ""}`
          : `Home room stands${entry.quiet ? " · quiet" : ""}${entry.pinned ? " · pinned" : ""}${ARRANGE_FRAME[space.n] ? " · house frame" : ""}`;
      return `<div class="item"><div class="item-title"><span>${escapeHtml(String(space.n).padStart(2, "0"))} · ${escapeHtml(space.name)}</span><span class="badge ${arrangeState.selected === space.n ? "warn" : "neutral"}">${arrangeState.selected === space.n ? "Chosen" : "Space"}</span></div><div class="item-meta">${escapeHtml(status)}</div><div class="item-actions"><button class="btn small" data-arrange-pick="${space.n}">Choose this space</button></div></div>`;
    }).join("");
    const n = arrangeState.selected;
    const space = FacesLib.spaceByNumber(n);
    const entry = arrangeEntry(n);
    let panel = "";
    if (n === 22 || n === 33) {
      panel = `<div class="item"><div class="item-title"><span>${escapeHtml(space.name)}</span></div><div class="item-meta">${n === 22 ? "Dù's post: the fairy lives here. It is never assigned to anything else." : "The Centre is you: your mark, your name, your keys. Nothing is ever hung in it."}</div></div>`;
    } else {
      const hangMap = FacesLib.hangMapFromArrangement(arrangeState.arrangement);
      const shelfKits = (arrangeState.shelf && arrangeState.shelf.kits) || [];
      const kitButtons = ARRANGE_FRAME[n]
        ? `<div class="item-meta">This space is part of the house frame (${escapeHtml(ARRANGE_FRAME[n])}): its home room cannot be unhung. It can be quieted or pinned.</div>`
        : shelfKits.filter((k) => k.installed).map((k) => {
            if (entry.kit === k.id) return `<button class="btn small" data-arrange-unhang="${escapeHtml(k.id)}">Give ${escapeHtml(k.name)} back to the Wall</button>`;
            if (hangMap[k.id] != null) return `<span class="item-meta">${escapeHtml(k.name)} already hangs in space ${escapeHtml(String(hangMap[k.id]))}.</span>`;
            if (k.homeSpace === n) return `<span class="item-meta">${escapeHtml(k.name)} already lives here: it is this space's home room.</span>`;
            return `<button class="btn small" data-arrange-hang="${escapeHtml(k.id)}">Hang ${escapeHtml(k.name)} here</button>`;
          }).join(" ") || `<div class="item-meta">Your Wall shelf is empty: take a kit down at the Wall first.</div>`;
      panel = `<div class="item"><div class="item-title"><span>${escapeHtml(String(n).padStart(2, "0"))} · ${escapeHtml(space.name)}</span></div>
        <div class="item-meta">${entry.kit ? `Hangs here: ${escapeHtml((window.__MACKSIE_KITS__ || {})[entry.kit]?.name || entry.kit)}. The home room (${escapeHtml(space.name)}) stays as the first card of this space's stack, one flip behind.` : `The home room stands here: ${escapeHtml(space.line)}`}</div>
        <div class="item-actions">${kitButtons}</div>
        <div class="item-actions">
          <button class="btn small" data-arrange-quiet="1">${entry.quiet ? "Unquiet this space" : "Quiet this space"}</button>
          <button class="btn small" data-arrange-pin="1">${entry.pinned ? "Unpin this space" : "Pin this space"}</button>
        </div></div>`;
    }
    // Wave 2: the chosen stack space's stack — the home room is
    // the stack's first card; the member's groupings stand
    // behind it as cards in the order below, stacked, moved and
    // taken off by hand here, flipped by hand on the butterfly.
    let stackPanel = "";
    if (FacesLib.STACK_SPACES.includes(n)) {
      const spaceGroupings = FacesLib.groupingsForSpace(arrangeState.groupings || [], n);
      const stackedIds = entry.stack || [];
      const stacked = stackedIds.map((id) => spaceGroupings.find((g) => g.id === id) || { id, name: id, missing: true });
      const unstacked = spaceGroupings.filter((g) => !stackedIds.includes(g.id));
      stackPanel = `<div class="item"><div class="item-title"><span>This space's stack</span></div>
        <div class="item-meta">The home room is the stack's first card. Your groupings stand behind it as cards, in the order below: flipped by hand on the butterfly; nothing rotates on its own.</div>
        ${stacked.map((g, i) => `<div class="item-actions"><span class="item-meta">Card ${i + 2}: ${escapeHtml(g.name)}${g.missing ? " (this grouping is gone: its card is skipped on the butterfly)" : ""}</span><button class="btn small" data-arrange-stack-up="${escapeHtml(g.id)}" ${i === 0 ? "disabled" : ""}>Move up</button><button class="btn small" data-arrange-unstack="${escapeHtml(g.id)}">Take off the stack</button></div>`).join("") || `<div class="item-meta">No groupings are stacked here yet.</div>`}
        ${unstacked.map((g) => `<div class="item-actions"><span class="item-meta">${escapeHtml(g.name)}, not stacked</span><button class="btn small" data-arrange-stack-add="${escapeHtml(g.id)}">Put on the stack</button></div>`).join("")}
      </div>`;
    }
    // Wave 2: the grouping manager — the member's own groupings
    // made, renamed, re-filled and removed, over the Core's
    // groupings roads. A grouping lives in one stack space; its
    // card stands in that space's stack when it is stacked.
    const groupingRows = (arrangeState.groupings || []).map((g) => `
      <div class="item"><div class="item-title"><span>${escapeHtml(g.name)}</span><span class="badge neutral">${escapeHtml(FacesLib.GROUPING_KIND_WORDS[g.space] || "Grouping")}</span></div>
      <div class="item-meta">Space ${g.space} · ${g.items.length} ${g.items.length === 1 ? "thing" : "things"}</div>
      <label class="module-search"><span>NAME</span><input id="grouping-name-${escapeHtml(g.id)}" type="text" value="${escapeHtml(g.name)}" /></label>
      <label class="module-search"><span>THINGS: ONE PER LINE</span><textarea id="grouping-items-${escapeHtml(g.id)}" rows="3">${escapeHtml(g.items.join("\n"))}</textarea></label>
      <div class="item-actions">
        <button class="btn small" data-grouping-save="${escapeHtml(g.id)}">Save this grouping</button>
        ${arrangeState.confirmGroupingRemove === g.id
          ? `<button class="btn small" data-grouping-remove-yes="${escapeHtml(g.id)}">Yes: remove it</button><button class="btn small" data-grouping-remove-no="1">Keep it</button>`
          : `<button class="btn small" data-grouping-remove="${escapeHtml(g.id)}">Remove this grouping</button>`}
      </div></div>`).join("");
    const groupingManager = `<h2 class="section-title">Your groupings</h2>
      <p class="hint">${escapeHtml(FacesLib.GROUPING_INTRO)}</p>
      ${arrangeState.groupings
        ? `<div class="item-list">${groupingRows || emptyHintHtml(`No groupings yet: make the first one below.`)}</div>`
        : `<p class="hint fetch-fail">Your groupings could not be fetched.</p>`}
      <div class="item"><div class="item-title"><span>Make a grouping</span></div>
      <label class="module-search"><span>NAME</span><input id="grouping-new-name" type="text" placeholder="Name this grouping" /></label>
      <label class="module-search"><span>WHERE IT LIVES</span><select id="grouping-new-space">
        <option value="3">Play (space 3): a Play collection</option>
        <option value="7">Photos (space 7): a Photos album</option>
        <option value="30">All-Apps (space 30): an All-Apps group</option>
      </select></label>
      <label class="module-search"><span>THINGS: ONE PER LINE</span><textarea id="grouping-new-items" rows="3" placeholder="One thing per line"></textarea></label>
      <div class="item-actions"><button class="btn small" data-grouping-create="1">Make this grouping</button></div></div>`;
    // Wave 3: the This desk section — which truth this desk
    // lives under, which truth the acts below are editing
    // (a standing line, never ambiguous), and the acts to
    // give this desk its own copy or drop it again.
    const desk = arrangeState.desk;
    const deskActs = desk && desk.copy
      ? (arrangeState.confirmDeskDrop
        ? `<button class="btn small" data-arrange-desk-drop-yes="1">Yes: drop this desk's copy</button><button class="btn small" data-arrange-desk-drop-no="1">Keep this desk's copy</button>`
        : `<button class="btn small" data-arrange-desk-drop="1">${escapeHtml(FacesLib.ARRANGEMENT_DEVICE_DROP_WORDS)}</button>`)
      : desk && desk.key
        ? `<button class="btn small" data-arrange-desk-make="1">${escapeHtml(FacesLib.ARRANGEMENT_DEVICE_MAKE_WORDS)}</button>`
        : "";
    const deskSection = `<div class="item"><div class="item-title"><span>This desk</span>${desk && desk.copy ? `<span class="badge warn">Own copy</span>` : `<span class="badge neutral">Shared</span>`}</div>
      <div class="item-meta">${escapeHtml(FacesLib.deskStandingWords(desk))}</div>
      <div class="item-meta">${escapeHtml(FacesLib.arrangeTruthWords(desk))}</div>
      ${deskActs ? `<div class="item-actions">${deskActs}</div>` : ""}
      ${desk && !desk.key ? `<div class="item-meta">${escapeHtml(FacesLib.ARRANGEMENT_DEVICE_NONAME_WORDS)}</div>` : ""}
    </div>`;
    body = `${deskSection}${panel}${stackPanel}<div class="item"><div class="item-actions">
      <button class="btn small" data-arrange-undo="1" ${arrangeState.undo.length === 0 ? "disabled" : ""}>Undo the last change</button>
      ${arrangeState.confirmReset
        ? `<button class="btn small" data-arrange-reset-yes="1">Yes: reset to the house set</button><button class="btn small" data-arrange-reset-no="1">Keep my arrangement</button>`
        : `<button class="btn small" data-arrange-reset="1">Reset to the house set</button>`}
      </div><div class="item-meta">Reset puts the canonical 33 back, exactly as a new member gets them. Undo steps back one change at a time, this session only.</div></div>
      ${groupingManager}
      <div class="item-list">${rows}</div>`;
  }
  return bbHead("Arrange my butterfly", "Pin favorites, hang kits, quiet what you do not use.", FacesLib.ARRANGEMENT_INTRO, arrangeState) + body;
}

async function loadArrangeFace() {
  if (arrangeState.loading) return;
  arrangeState.loading = true;
  try {
    // Wave 3: the face edits THIS desk's truth — the
    // effective arrangement when this desk keeps its own
    // copy, the shared arrangement when it follows it. The
    // desk view rides along so the face can always say
    // which truth it is editing, and writes route by it.
    const desk = await dp0Faces().arrangementDeskRead();
    arrangeState.desk = desk;
    deskArrangement = desk;
    arrangeState.arrangement = desk.effective;
    window.__MACKSIE_LAYOUT__ = desk.effective;
    arrangementLoaded = true;
    let degraded = false;
    try {
      arrangeState.shelf = await dp0Faces().wallShelf(FacesLib.hangMapFromArrangement(arrangeState.arrangement));
      window.__MACKSIE_KITS__ = FacesLib.kitDirectory(arrangeState.shelf.kits);
    } catch (error) { arrangeState.shelf = null; degraded = true; }
    try {
      const view = await dp0Faces().groupingsRead();
      arrangeState.groupings = view.groupings;
      window.__MACKSIE_GROUPING_LIST__ = view.groupings;
      window.__MACKSIE_GROUPINGS__ = FacesLib.groupingsById(view.groupings);
    } catch (error) { arrangeState.groupings = null; degraded = true; }
    arrangeState.failed = degraded; arrangeState.error = null;
  } catch (error) { arrangeState.failed = true; arrangeState.error = playCleanError(error); }
  arrangeState.loading = false;
  bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
}

/** Save one edited truth through the road that owns it:
 *  when this desk keeps its own copy, the edit lands in
 *  the copy (as its differences from the shared truth);
 *  when it follows the shared arrangement, the edit is a
 *  shared whole-file write, exactly as before Wave 3.
 *  Answers the truth the face now stands on — this desk's
 *  effective arrangement, either way. */
async function arrangeSaveTruth(next) {
  if (arrangeState.desk && arrangeState.desk.copy) {
    const desk = await dp0Faces().arrangementDeskWrite(arrangeState.desk.shared, next);
    arrangeState.desk = desk;
    deskArrangement = desk;
    return desk.effective;
  }
  const saved = await dp0Faces().arrangementWrite(next);
  if (arrangeState.desk) {
    arrangeState.desk.shared = saved;
    arrangeState.desk.effective = saved;
    deskArrangement = arrangeState.desk;
  }
  return saved;
}

async function arrangeWrite(next, noteWords) {
  const previous = arrangeState.arrangement;
  try {
    const saved = await arrangeSaveTruth(next);
    arrangeState.undo.push(previous);
    if (arrangeState.undo.length > 50) arrangeState.undo.shift();
    arrangeState.arrangement = saved;
    window.__MACKSIE_LAYOUT__ = saved;
    arrangeState.note = noteWords; arrangeState.noteTone = "ok";
    arrangeState.confirmReset = false;
    if (arrangeState.shelf) arrangeState.shelf = null;
  } catch (error) {
    arrangeState.note = playCleanError(error); arrangeState.noteTone = "err";
  }
  bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  loadArrangeFace();
}

/** One grouping write over the Core's groupings roads: the
 *  answer replaces the standing list whole, here and in the
 *  shell's stack state, and the Core's own refusal sentence
 *  stands in the note when it refuses. */
async function groupingsWrite(action, noteWords) {
  try {
    const view = await action();
    arrangeState.groupings = view.groupings;
    window.__MACKSIE_GROUPING_LIST__ = view.groupings;
    window.__MACKSIE_GROUPINGS__ = FacesLib.groupingsById(view.groupings);
    arrangeState.note = noteWords; arrangeState.noteTone = "ok";
    arrangeState.confirmGroupingRemove = null;
  } catch (error) {
    arrangeState.note = playCleanError(error); arrangeState.noteTone = "err";
  }
  bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
}

/** A grouping's things, from the one-per-line words in its field. */
function groupingItemsFromText(text) {
  return String(text || "").split("\n").map((line) => line.trim()).filter(Boolean);
}

function bindArrangeFace() {
  document.querySelectorAll("[data-arrange-stack-add]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    const stack = [...(entry.stack || []), btn.getAttribute("data-arrange-stack-add")];
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, stack }), "Stacked: its card stands behind the home room, flipped by hand.");
  }));
  document.querySelectorAll("[data-arrange-unstack]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    const stack = (entry.stack || []).filter((id) => id !== btn.getAttribute("data-arrange-unstack"));
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, stack }), "Taken off the stack: the grouping itself still stands below.");
  }));
  document.querySelectorAll("[data-arrange-stack-up]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    const stack = [...(entry.stack || [])];
    const at = stack.indexOf(btn.getAttribute("data-arrange-stack-up"));
    if (at > 0) { const [moved] = stack.splice(at, 1); stack.splice(at - 1, 0, moved); }
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, stack }), "Moved up: the stack keeps the order you give it.");
  }));
  document.querySelectorAll("[data-grouping-create]").forEach((btn) => btn.addEventListener("click", () => {
    const name = (document.getElementById("grouping-new-name")?.value || "").trim();
    if (!name) {
      arrangeState.note = "A grouping needs a name first: type its name, then make it."; arrangeState.noteTone = "err";
      bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
      return;
    }
    const space = Number(document.getElementById("grouping-new-space")?.value || 7);
    const items = groupingItemsFromText(document.getElementById("grouping-new-items")?.value);
    const id = FacesLib.groupingIdFor(name, arrangeState.groupings || []);
    groupingsWrite(() => dp0Faces().groupingsSave({ id, space, name, items }), "Made: stack it from its space's panel above whenever you like.");
  }));
  document.querySelectorAll("[data-grouping-save]").forEach((btn) => btn.addEventListener("click", () => {
    const id = btn.getAttribute("data-grouping-save");
    const grouping = (arrangeState.groupings || []).find((g) => g.id === id);
    if (!grouping) return;
    const name = (document.getElementById(`grouping-name-${id}`)?.value || "").trim();
    const items = groupingItemsFromText(document.getElementById(`grouping-items-${id}`)?.value);
    groupingsWrite(() => dp0Faces().groupingsSave({ id, space: grouping.space, name, items }), "Saved.");
  }));
  document.querySelectorAll("[data-grouping-remove]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.confirmGroupingRemove = btn.getAttribute("data-grouping-remove");
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-grouping-remove-no]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.confirmGroupingRemove = null;
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-grouping-remove-yes]").forEach((btn) => btn.addEventListener("click", () => {
    const id = btn.getAttribute("data-grouping-remove-yes");
    groupingsWrite(() => dp0Faces().groupingsRemove(id), "Removed: a stack that named it skips its card, in words.");
  }));
  document.querySelectorAll("[data-arrange-pick]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.selected = Number(btn.getAttribute("data-arrange-pick")) || 23;
    arrangeState.confirmReset = false;
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-arrange-hang]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, kit: btn.getAttribute("data-arrange-hang") }), "Hung. The home room stays one flip behind it.");
  }));
  document.querySelectorAll("[data-arrange-unhang]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, kit: null }), "Given back: the home room stands in front again.");
  }));
  document.querySelectorAll("[data-arrange-quiet]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, quiet: !entry.quiet }), entry.quiet ? "Unquieted." : "Quieted: the name stays, and it still opens.");
  }));
  document.querySelectorAll("[data-arrange-pin]").forEach((btn) => btn.addEventListener("click", () => {
    const n = arrangeState.selected;
    const entry = arrangeEntry(n);
    arrangeWrite(FacesLib.withSpaceEntry(arrangeState.arrangement, n, { ...entry, pinned: !entry.pinned }), entry.pinned ? "Unpinned." : "Pinned: it wears your accent and stands in your row.");
  }));
  document.querySelectorAll("[data-arrange-undo]").forEach((btn) => btn.addEventListener("click", async () => {
    const previous = arrangeState.undo.pop();
    if (!previous) return;
    try {
      const saved = await arrangeSaveTruth(previous);
      arrangeState.arrangement = saved;
      window.__MACKSIE_LAYOUT__ = saved;
      arrangeState.note = "Undone."; arrangeState.noteTone = "ok";
      arrangeState.shelf = null;
    } catch (error) { arrangeState.note = playCleanError(error); arrangeState.noteTone = "err"; }
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
    loadArrangeFace();
  }));
  document.querySelectorAll("[data-arrange-reset]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.confirmReset = true;
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-arrange-reset-no]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.confirmReset = false;
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-arrange-reset-yes]").forEach((btn) => btn.addEventListener("click", async () => {
    const previous = arrangeState.arrangement;
    try {
      const saved = await dp0Faces().arrangementReset();
      arrangeState.undo.push(previous);
      arrangeState.arrangement = saved;
      window.__MACKSIE_LAYOUT__ = saved;
      // Reset puts the member's whole file down — this
      // desk's copy goes with it, and the desk follows the
      // shared butterfly again. The reload below re-reads
      // the desk's standing from the Core.
      arrangeState.desk = null;
      deskArrangement = null;
      arrangeState.note = "Reset to the house set: the canonical 33 stand again."; arrangeState.noteTone = "ok";
      arrangeState.confirmReset = false;
      arrangeState.shelf = null;
    } catch (error) { arrangeState.note = playCleanError(error); arrangeState.noteTone = "err"; }
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
    loadArrangeFace();
  }));
  document.querySelectorAll("[data-arrange-desk-make]").forEach((btn) => btn.addEventListener("click", async () => {
    try {
      const desk = await dp0Faces().arrangementDeskMake();
      arrangeState.desk = desk;
      deskArrangement = desk;
      arrangeState.arrangement = desk.effective;
      window.__MACKSIE_LAYOUT__ = desk.effective;
      arrangeState.note = "This desk has its own copy now: what you arrange here stays on this desk, and your other devices keep your butterfly as it is."; arrangeState.noteTone = "ok";
      arrangeState.confirmDeskDrop = false;
      arrangeState.shelf = null;
    } catch (error) { arrangeState.note = playCleanError(error); arrangeState.noteTone = "err"; }
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
    loadArrangeFace();
  }));
  document.querySelectorAll("[data-arrange-desk-drop]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.confirmDeskDrop = true;
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-arrange-desk-drop-no]").forEach((btn) => btn.addEventListener("click", () => {
    arrangeState.confirmDeskDrop = false;
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
  }));
  document.querySelectorAll("[data-arrange-desk-drop-yes]").forEach((btn) => btn.addEventListener("click", async () => {
    try {
      const desk = await dp0Faces().arrangementDeskDrop();
      arrangeState.desk = desk;
      deskArrangement = desk;
      arrangeState.arrangement = desk.effective;
      window.__MACKSIE_LAYOUT__ = desk.effective;
      arrangeState.note = "Dropped: this desk follows your butterfly again, the same on every device."; arrangeState.noteTone = "ok";
      arrangeState.confirmDeskDrop = false;
      arrangeState.shelf = null;
    } catch (error) { arrangeState.note = playCleanError(error); arrangeState.noteTone = "err"; }
    bbRepaint("arrange", renderArrangeFace, bindArrangeFace);
    loadArrangeFace();
  }));
  if (FacesLib.loadGate(arrangeState, !!arrangeState.arrangement, Date.now())) loadArrangeFace();
  else if (arrangeState.arrangement && FacesLib.loadGate(arrangeState, !!arrangeState.shelf, Date.now())) loadArrangeFace();
}


/* ---------------- Lantern — the built-in browser ----------------
 *
 * Run #3, Lane 4. The audit found no Lantern in code — the name
 * lived in the Charter and the door-game's wards only — so this
 * face is the first Lantern room, on the ranking the founder
 * settled: (1) a native app window first, (2) remote-browser
 * streaming only as an opt-in, (3) allowed iframes, (4) the
 * public-pages proxy for public logged-out pages only, and a
 * signed-in page is never proxied. The pure heart is LanternLib
 * (dist/lantern.js); the tests pin the ranking and the Tor rules.
 *
 * Search: words go to Macksie's own search (the #/search face —
 * unifiedSearch over spaces, apps, people and files, with the
 * Commons directory behind it). No web crawler exists in the
 * trees; Lantern does not pretend one does. In Tor mode, words
 * go to Ahmia, the onion search provider.
 *
 * Tor: an explicit per-window choice below. Its context is
 * separate and carries no Macksie sign-in; Macksie addresses
 * refuse it; .onion addresses open only inside it. NO FAKE TOR:
 * no Tor transport is installed on this computer yet, so the
 * Tor window says so in plain words (LanternLib.TOR_HONESTY)
 * and never falls back to a direct connection.
 */
let lanternState = { input: "", torMode: false, remoteOptIn: false, plan: null, viewUrl: "", proxied: null, note: "", noteTone: "", loading: false, failed: false, error: null };

function renderLanternFace() {
  const plan = lanternState.plan;
  let planHtml = "";
  if (plan && plan.refused) {
    planHtml = `<p class="hint">${escapeHtml(plan.refused)}</p>`;
  } else if (plan) {
    const rows = plan.steps.map((step, i) => {
      const first = i === 0 ? ": the first road, the one Lantern takes" : "";
      const unavailable = step.available === false ? `<div class="item-meta">${escapeHtml(step.whyUnavailable)}</div>` : "";
      const action = step.how === "macksie-search"
        ? `<button class="btn small" data-lantern-step="${escapeHtml(step.how)}">Search Macksie</button>`
        : step.how === "in-app-route"
          ? `<a class="btn small" href="${escapeHtml(step.route)}">Open</a>`
          : step.available === false
            ? ""
            : `<button class="btn small" data-lantern-step="${escapeHtml(step.how)}" data-lantern-url="${escapeHtml(step.url || "")}">Open this way</button>`;
      return `<div class="item"><div class="item-title"><span>${i + 1}. ${escapeHtml(step.label)}${first}</span></div>${unavailable}<div class="item-actions">${action}</div></div>`;
    }).join("");
    const tryHere = plan.input && plan.input.kind === "url" && !lanternState.torMode && plan.steps[0] && plan.steps[0].how === "native-window"
      ? `<div class="item"><div class="item-title"><span>Show here, inside Lantern</span></div><div class="item-meta">The iframe road: Lantern cannot know ahead whether this page allows framing. If it refuses, the frame stays blank: the window road above still stands.</div><div class="item-actions"><button class="btn small" data-lantern-step="iframe" data-lantern-url="${escapeHtml(plan.steps[0].url)}">Try showing here</button></div></div>`
      : "";
    planHtml = `<h2 class="section-title">How this opens</h2><div class="item-list">${rows}${tryHere}</div>`
      + (plan.note ? `<p class="hint">${escapeHtml(plan.note)}</p>` : "");
  }
  const view = lanternState.viewUrl
    ? `<h2 class="section-title">Showing here</h2><p class="hint">${escapeHtml(lanternState.viewUrl)}: <a href="#/lantern" data-lantern-close-view>close this view</a> and you are back at the Lantern door. The way out is always this page's own back road: the butterfly home stands one tap up, as everywhere.</p><iframe class="ward-frame" title="Lantern view" src="${escapeHtml(lanternState.viewUrl)}"></iframe>`
    : "";
  const proxiedView = lanternState.proxied
    ? `<h2 class="section-title">Showing here: through the public-pages proxy</h2><p class="hint">${escapeHtml(lanternState.proxied.url)}: carried by your Core as a public, signed-out page: nothing of your sign-in was sent, and the page set no cookies. <a href="#/lantern" data-lantern-close-view>close this view</a> and you are back at the Lantern door.</p><iframe class="ward-frame" title="Lantern proxied view" sandbox="" srcdoc="${escapeHtml(lanternState.proxied.body || "")}"></iframe>`
    : "";
  const torBanner = lanternState.torMode ? `<p class="hint">${escapeHtml(LanternLib.TOR_HONESTY)}</p>` : "";
  return bbHead("Lantern", "The built-in browser.", "Lantern opens the web from inside Macksie. An address opens in its own window first; the other roads: a streamed browser only if you turn it on, a page shown here when it allows framing, and the public-pages proxy for public signed-out pages: stand in that order, in words, before you choose. Words instead of an address search Macksie itself: its spaces, apps, people, files and the Commons directory.", lanternState)
    + `<form id="lantern-form"><label class="module-search"><span>ADDRESS OR WORDS TO SEARCH</span><input id="lantern-box" type="search" autocomplete="off" placeholder="example.org, or words to search Macksie" value="${escapeHtml(lanternState.input)}" /></label>
    <div class="item-actions"><button class="btn" type="submit">Open</button></div></form>`
    + `<label class="hint"><input type="checkbox" id="lantern-tor" ${lanternState.torMode ? "checked" : ""} /> Tor mode for this window: a separate, signed-out window. Macksie addresses refuse Tor mode, .onion addresses open only in it, and no signed-in session ever travels over Tor.</label>`
    + `<label class="hint"><input type="checkbox" id="lantern-remote" ${lanternState.remoteOptIn ? "checked" : ""} /> Allow the streamed remote browser as a road (off unless you turn it on).</label>`
    + torBanner
    + planHtml
    + view
    + proxiedView;
}

function bindLanternFace() {
  const form = document.getElementById("lantern-form");
  form?.addEventListener("submit", (event) => {
    event.preventDefault();
    const box = document.getElementById("lantern-box");
    lanternState.input = box ? box.value : "";
    lanternState.plan = LanternLib.planOpen(lanternState.input, {
      torMode: lanternState.torMode,
      remoteOptIn: lanternState.remoteOptIn,
      iframeAllowed: null,
    });
    lanternState.viewUrl = "";
    lanternState.proxied = null;
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
  });
  document.getElementById("lantern-tor")?.addEventListener("change", (event) => {
    lanternState.torMode = !!event.target.checked;
    lanternState.plan = null;
    lanternState.viewUrl = "";
    lanternState.proxied = null;
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
  });
  document.getElementById("lantern-remote")?.addEventListener("change", (event) => {
    lanternState.remoteOptIn = !!event.target.checked;
  });
  document.querySelectorAll("[data-lantern-close-view]").forEach((link) => link.addEventListener("click", (event) => {
    event.preventDefault();
    lanternState.viewUrl = "";
    lanternState.proxied = null;
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
  }));
  document.querySelectorAll("[data-lantern-step]").forEach((btn) => btn.addEventListener("click", () => {
    const how = btn.getAttribute("data-lantern-step");
    const url = btn.getAttribute("data-lantern-url") || "";
    if (how === "macksie-search" && lanternState.plan) {
      searchState.query = lanternState.plan.steps[0].query || "";
      searchState.sources = null;
      location.hash = "#/search";
      return;
    }
    if (how === "native-window" || how === "ahmia") {
      window.open(url, "_blank");
      return;
    }
    if (how === "iframe") {
      lanternState.viewUrl = url;
      const el = document.getElementById("page");
      if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
      return;
    }
    if (how === "proxy") {
      // The Core's public-pages proxy road (Run #4): the Core
      // checks the address again itself, sends nothing of the
      // member's sign-in, and answers with the page or a
      // plain-words refusal, which is shown where the member
      // stands.
      lanternState.note = "Carrying that page through the public-pages proxy…";
      lanternState.noteTone = "";
      apiPost("/lantern/proxy", { url }).then((page) => {
        lanternState.proxied = page;
        lanternState.note = "";
        const el = document.getElementById("page");
        if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
      }).catch((error) => {
        lanternState.note = String(error && error.message ? error.message : error);
        lanternState.noteTone = "bad";
        const el = document.getElementById("page");
        if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
      });
      const el = document.getElementById("page");
      if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
      return;
    }
    // remote-stream, tor-onion, tor-clearnet: named roads
    // whose transport is not built — say so where the member
    // stands, never fake the opening.
    lanternState.note = how.startsWith("tor")
      ? LanternLib.TOR_HONESTY
      : "That road is named in Lantern's ranking but is not built yet, nothing was opened, and nothing was sent anywhere.";
    lanternState.noteTone = "bad";
    const el = document.getElementById("page");
    if (el) { el.innerHTML = renderLanternFace(); bindLanternFace(); dp0AfterRender("lantern"); }
  }));
  const box = document.getElementById("lantern-box");
  if (box && !lanternState.input) box.focus();
}
