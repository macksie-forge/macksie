/* Commons: the pure logic and the Core roads of the knowledge commons.
 *
 * Commons is where you read, learn and share what you know. Every road
 * named here already stands in the Core:
 *   core/src/routes/boards.rs   the forums: the founded boards and one
 *                               board's posts (members only; a member
 *                               sees their own held posts, marked)
 *   core/src/routes/books.rs    the free books: search the Project
 *                               Gutenberg catalogue, a book's text, its
 *                               cover (open to everyone)
 *   core/src/routes/herald.rs   the Herald's works: this Core's
 *                               publications (Commons shows only the
 *                               published ones, never a draft)
 * Speaking, flagging and the Ten Marks stay where the Core puts them:
 * a board's talk happens in Plaza (Commons hands the board over), and
 * nothing here removes, hides or marks a post. Nothing here invents a
 * road or holds made-up rows: an empty answer is shown as empty, and a
 * shelf with no road says so. Plain JS (no JSX) so node --test can
 * import it. */
import { coreBlobRequest, coreRequest } from "./coreClient.js";

const q = encodeURIComponent;

/* ---------------- the roads ---------------- */

export const commonsRoads = {
  boards: () => coreRequest("/api/v1/boards"),
  board: (topicId) => coreRequest(`/api/v1/boards/${q(topicId)}`),
  books: ({ words = "", topic = "", page = 1 } = {}) => coreRequest(`/api/v1/books?${bookQuery({ words, topic, page })}`),
  bookText: async (id) => (await coreBlobRequest(`/api/v1/books/${q(bookId(id))}/text`)).text(),
  bookCover: (id) => coreBlobRequest(`/api/v1/books/${q(bookId(id))}/cover`),
  works: () => coreRequest("/api/v1/herald/publications"),
};

/** The books road reads q, topic and page (books.rs search()). */
export function bookQuery({ words = "", topic = "", page = 1 } = {}) {
  const params = new URLSearchParams();
  const w = String(words || "").trim().slice(0, 120);
  const t = String(topic || "").trim().slice(0, 60);
  if (w) params.set("q", w);
  if (t) params.set("topic", t);
  const p = Math.max(1, Math.min(2000, Math.floor(Number(page) || 1)));
  if (p > 1) params.set("page", String(p));
  return params.toString();
}

/** A Gutenberg id is a whole number (books.rs: Path<u64>). */
export function bookId(id) {
  const n = Math.floor(Number(id));
  return Number.isFinite(n) && n > 0 ? n : 0;
}

/* ---------------- the words ---------------- */

export const commonsWords = {
  title: "Commons",
  line: "Read, learn and share what you know.",
  forums: "Forums",
  forumsLine: "Boards where members talk about what they know. Read here, talk in Plaza.",
  archive: "Archive",
  archiveLine: "Free books to read right here, and the writing published on this Herald.",
  wiki: "Wiki",
  searchHint: "Search books, forums and writing",
  searchSays: "Searches free books by title and author, every forum's name and posts, and the Herald's published writing.",
};

/** The Library's topic chips, the same shelves the books road reads. */
export const BOOK_TOPICS = [
  ["", "Most read"], ["adventure", "Adventure"], ["mystery", "Mystery"], ["love", "Romance"],
  ["science fiction", "Science fiction"], ["children", "Children"], ["poetry", "Poetry"],
  ["history", "History"], ["philosophy", "Philosophy"], ["science", "Science"],
];

/** Shelves the design asks for that no Core road fills yet. Each one is
 *  shown as an honest empty slot, and where another app already holds
 *  that kind of thing, it points there. */
export const SHELVES_NOT_YET = [
  { id: "audio", name: "Audiobooks", words: "Free audiobooks are not on the shelves yet.", go: null },
  { id: "films", name: "Films", words: "A shelf of free films is not built yet. Videos people here share are in Ivy.", go: { label: "Open Ivy", route: "#/ward/ivy" } },
  { id: "maps", name: "Maps", words: "Maps are not in the Archive yet. The map of the world is in Lantern.", go: { label: "Open Lantern", route: "#/lantern" } },
  { id: "uploads", name: "Your uploads", words: "Uploading your own work under a free licence is not built yet.", go: null },
];

export const WIKI_WORDS = {
  title: "The wiki is not built yet",
  line: "A wiki is pages anyone can edit, with every change kept so nothing is lost. The Core has no home for those pages yet, so there is nothing to show here. When it does, the pages will appear in this tab.",
  meanwhile: "Until then, ask and answer in the forums, and read the free books in the Archive.",
};

export const SHADES = [["day", "Day"], ["sepia", "Sepia"], ["night", "Night"]];

/* ---------------- plain errors ---------------- */

export function plainWords(error) {
  let text = String((error && error.message) || error || "").trim();
  text = text.replace(/^Error:\s*/, "");
  if (!text || /HTTP \d{3}|invalid response|Failed to fetch|NetworkError|Core request failed|not running/i.test(text)) {
    return "Commons could not reach the Core just now. Try again in a moment.";
  }
  if (/name or word not accepted/i.test(text)) return "Sign in to Macksie to read the forums.";
  if (/No board stands/i.test(text)) return "That board is not here any more.";
  return text.replace(/\s*\u2014\s*/g, ": ").replace(/\s*\u2013\s*/g, ", ");
}

/* ---------------- forums (boards.rs) ---------------- */

const GIFT_WORDS = { time: "Time", talent: "Talent", treasure: "Treasure" };

/** The list answer ({member, boards}) as rows, newest board first.
 *  A board whose Plaza topic is gone keeps its gift for a name. */
export function boardsView(answer) {
  const boards = Array.isArray(answer?.boards) ? answer.boards : [];
  const rows = boards.map((b) => ({
    topicId: String(b.topic_id || ""),
    name: String(b.name || "").trim() || `${GIFT_WORDS[b.gift] || "A"} board`,
    gift: GIFT_WORDS[b.gift] || "",
    host: String(b.inviter || ""),
    guest: String(b.invitee || ""),
    founded: Number(b.founded_at_unix) || 0,
  })).filter((b) => b.topicId);
  rows.sort((a, b) => b.founded - a.founded || a.name.localeCompare(b.name));
  return { member: String(answer?.member || ""), boards: rows };
}

/** One board's read: its rules, and its posts threaded by the reply
 *  road (parent_post_id), oldest first, each reply under its parent.
 *  Held posts arrive only when they are the member's own; they are
 *  marked, never hidden or changed. */
export function boardView(answer) {
  const posts = (Array.isArray(answer?.posts) ? answer.posts : []).map((p) => ({
    id: String(p.post_id || ""),
    parent: p.parent_post_id ? String(p.parent_post_id) : "",
    author: String(p.author || ""),
    body: String(p.body || ""),
    at: Number(p.created_at_unix) || 0,
    held: !!p.held,
    placedBy: p.placed_by ? String(p.placed_by) : "",
  })).filter((p) => p.id);
  const ids = new Set(posts.map((p) => p.id));
  const kids = new Map();
  const roots = [];
  for (const p of posts) {
    if (p.parent && ids.has(p.parent) && p.parent !== p.id) {
      if (!kids.has(p.parent)) kids.set(p.parent, []);
      kids.get(p.parent).push(p);
    } else roots.push(p);
  }
  const byTime = (a, b) => a.at - b.at;
  const out = [];
  const seen = new Set();
  const walk = (p, depth) => {
    if (seen.has(p.id)) return;
    seen.add(p.id);
    out.push({ ...p, depth: Math.min(depth, 4) });
    (kids.get(p.id) || []).sort(byTime).forEach((k) => walk(k, depth + 1));
  };
  roots.sort(byTime).forEach((p) => walk(p, 0));
  const b = answer?.board || {};
  return {
    member: String(answer?.member || ""),
    topicId: String(b.topic_id || ""),
    name: String(answer?.topic?.name || b.name || "").trim() || "A board",
    rules: String(answer?.topic?.rules || "").trim(),
    host: String(b.inviter || ""),
    posts: out,
    count: out.length,
  };
}

/* ---------------- the archive: books (books.rs) ---------------- */

export function booksView(answer) {
  const books = (Array.isArray(answer?.books) ? answer.books : [])
    .filter((b) => b && b.readable !== false && bookId(b.id))
    .map((b) => ({
      id: bookId(b.id),
      title: String(b.title || "").trim() || "Untitled",
      by: (Array.isArray(b.authors) ? b.authors : []).join(", ") || "Unknown author",
      authors: Array.isArray(b.authors) ? b.authors : [],
      cover: !!b.has_cover,
    }));
  return { books, count: Number(answer?.count) || 0, page: Number(answer?.page) || 1, hasNext: !!answer?.has_next };
}

/** A Gutenberg text cut into paragraphs, the way the Library reads it. */
export function paragraphs(text) {
  return String(text || "")
    .replace(/\[Illustration[^\]]{0,800}\]/gi, "")
    .split(/\n\s*\n/)
    .map((p) => p.replace(/\s*\n\s*/g, " ").trim())
    .filter(Boolean);
}

export function isHeading(p) {
  const words = String(p || "");
  return words.length < 80 && (/^(chapter|book|part|volume|act|scene|canto|stave)\b/i.test(words) || (/^[^a-z]+$/.test(words) && /[A-Z]{3}/.test(words)));
}

/* ---------------- the archive: the Herald's works (herald.rs) ---------------- */

const KIND_WORDS = { article: "Article", newsletter: "Newsletter", book: "Book" };

/** The Herald list answer ({publications, tip}) as published works only,
 *  newest first. The owner's road also carries drafts; a draft is never
 *  shown in Commons. */
export function worksView(answer) {
  const list = Array.isArray(answer?.publications) ? answer.publications : Array.isArray(answer) ? answer : [];
  return list
    .filter((p) => p && p.status === "published")
    .map((p) => ({
      id: String(p.publication_id || ""),
      kind: KIND_WORDS[p.kind] || "Writing",
      title: String(p.title || "").trim() || "Untitled",
      summary: String(p.summary || "").trim(),
      body: String(p.body || ""),
      author: String(p.author_identity || ""),
      at: Number(p.published_at_unix || p.updated_at_unix) || 0,
    }))
    .filter((w) => w.id)
    .sort((a, b) => b.at - a.at);
}

/* ---------------- one search ---------------- */

/** The words a search looks for: lowercase, at most eight. */
export function terms(words) {
  return String(words || "").toLowerCase().split(/\s+/).map((t) => t.trim()).filter(Boolean).slice(0, 8);
}

const hasAll = (hay, ts) => ts.length > 0 && ts.every((t) => hay.includes(t));

/** Boards whose name matches, and posts that hold every word. */
export function matchForums(boards, reads, words) {
  const ts = terms(words);
  if (!ts.length) return [];
  const hits = [];
  for (const b of boards || []) {
    if (hasAll(`${b.name} ${b.gift}`.toLowerCase(), ts)) hits.push({ board: b, post: null });
    const read = reads?.get?.(b.topicId);
    for (const p of read?.posts || []) {
      if (hasAll(`${p.body} ${p.author}`.toLowerCase(), ts)) hits.push({ board: b, post: p });
    }
  }
  return hits.slice(0, 40);
}

export function matchWorks(works, words) {
  const ts = terms(words);
  if (!ts.length) return [];
  return (works || []).filter((w) => hasAll(`${w.title} ${w.summary} ${w.body} ${w.author}`.toLowerCase(), ts)).slice(0, 20);
}

/** A few words of a post or work around the first match. */
export function snippet(text, words, size = 160) {
  const flat = String(text || "").replace(/\s+/g, " ").trim();
  const t = terms(words)[0];
  const at = t ? flat.toLowerCase().indexOf(t) : -1;
  if (flat.length <= size) return flat;
  const start = at > 40 ? at - 40 : 0;
  const cut = flat.slice(start, start + size).trim();
  return `${start > 0 ? "..." : ""}${cut}...`;
}

/** The most boards one search reads, so a search stays quick. */
export const SEARCH_BOARD_READS = 24;

/* ---------------- small words ---------------- */

export function ago(unix, now = Date.now()) {
  const s = Math.max(0, Math.floor(now / 1000) - (Number(unix) || 0));
  if (!unix) return "";
  if (s < 60) return "just now";
  if (s < 3600) return `${Math.floor(s / 60)} min ago`;
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`;
  if (s < 86400 * 30) return `${Math.floor(s / 86400)} d ago`;
  return new Date(unix * 1000).toLocaleDateString();
}

export function postsWords(n) {
  return n === 1 ? "1 post" : `${n} posts`;
}

/* ---------------- kept on this computer ----------------
 * The reader's page shade is kept here. The text size, the place in a
 * book and the books you opened are the Library's own keys, so a book
 * opened in either place opens at the same page. Nothing leaves this
 * computer. */

export const SHADE_KEY = "macksie.commons.shade";
export const SIZE_KEY = "macksie.library.size";
export const RECENT_KEY = "macksie.library.recent";
export const placeKey = (id) => `macksie.library.at.${bookId(id)}`;
export const PLAZA_OPEN_KEY = "macksie.plaza.open";

export function loadShade(store) {
  try { const s = store?.getItem(SHADE_KEY); return SHADES.some(([k]) => k === s) ? s : "day"; } catch { return "day"; }
}
export function saveShade(store, shade) {
  try { if (SHADES.some(([k]) => k === shade)) store?.setItem(SHADE_KEY, shade); } catch { /* full or refused */ }
}
export function loadSize(store) {
  try { const n = Number(store?.getItem(SIZE_KEY)); return n >= 14 && n <= 30 ? n : 19; } catch { return 19; }
}
export function saveSize(store, size) {
  const n = Math.max(14, Math.min(30, Math.round(Number(size) || 19)));
  try { store?.setItem(SIZE_KEY, String(n)); } catch { /* full or refused */ }
  return n;
}
export function loadPlace(store, id) {
  try { return Math.max(0, Number(store?.getItem(placeKey(id))) || 0); } catch { return 0; }
}
export function savePlace(store, id, at) {
  try { store?.setItem(placeKey(id), String(Math.max(0, Math.floor(Number(at) || 0)))); } catch { /* full or refused */ }
}
export function recentBooks(store) {
  try {
    const list = JSON.parse(store?.getItem(RECENT_KEY) || "[]");
    return Array.isArray(list) ? list.filter((b) => bookId(b?.id)).slice(0, 12) : [];
  } catch { return []; }
}
export function rememberBook(store, book) {
  const id = bookId(book?.id);
  if (!id) return;
  const list = recentBooks(store).filter((b) => bookId(b.id) !== id);
  list.unshift({ id, title: String(book.title || ""), authors: Array.isArray(book.authors) ? book.authors : [] });
  try { store?.setItem(RECENT_KEY, JSON.stringify(list.slice(0, 12))); } catch { /* full or refused */ }
}

/* ---------------- ways out to other apps ----------------
 * Inside the desktop shell Commons is a framed room; another app opens
 * by the shell's own address. A board's talk opens in Plaza through one
 * same-origin key, the way Tavern is handed a room. */

export function handBoardToPlaza(store, topicId) {
  try { if (topicId) store?.setItem(PLAZA_OPEN_KEY, String(topicId)); } catch { /* Plaza opens on its topics */ }
}

/** Plaza's side: the board Commons handed over, read once. */
export function takePlazaHandoff(store) {
  try {
    const id = store?.getItem(PLAZA_OPEN_KEY) || "";
    if (id) store.removeItem(PLAZA_OPEN_KEY);
    return id;
  } catch { return ""; }
}
