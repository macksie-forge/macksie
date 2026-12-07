'use strict';
/* Macksie Core v0.1 — First Six: onboarding, word hubs, questions + Seals,
   threads, Pulse, search, Dispatch, Foundry, Black Hole.
   Zero dependencies (Node >= 20). Pure handlers: every function takes plain
   args and returns { code, body } (plus optional mails[] for the server to
   deliver). Persistence is a versioned JSON store with migrations. */
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const CORE_SCHEMA = 5;
const SESSION_TTL_MS = 30 * 24 * 3600 * 1000; // Manor keys expire after 30 days
// The Dark Side gate is an editable experimental rule — never canon, never
// hardcoded at call sites. { character, seals (sorted ids), version }.
function defaultDarksideRule() {
  return { character: 'troll', seals: ['evil', 'liberty', 'troll'], version: 1, note: 'Initial experimental combination. Editable, reversible, not canon.', updatedAt: new Date().toISOString() };
}
const CORE_FILE = 'macksie-core.json';
const SECRET_FILE = 'macksie-secret';

function dataFile(dataDir) { return path.join(dataDir, CORE_FILE); }

function blankDB() {
  return {
    schema: CORE_SCHEMA, seq: 1,
    accounts: [], answers: [], questions: [], replies: [],
    words: {}, seals: defaultSeals(), flags: [], blocks: [],
    notifications: [], messages: [], keeps: [], tasks: [],
    idempotency: {}, events: [],
    butterfly: { configs: {}, rule: defaultDarksideRule() },
    accords: [],
    proposals: [], kin: [], bridges: [],
  };
}

const DEFAULT_SEALS = [
  ['dame', 'Dame', 'Craft, care and making things well.'],
  ['knight', 'Knight', 'Courage, protection and service.'],
  ['troll', 'Troll', 'Mischief, anonymity and bridge-dwelling.'],
  ['good', 'Good', 'Kindness and decency.'],
  ['bad', 'Bad', 'Rough edges and trouble.'],
  ['evil', 'Evil', 'Darkness and harm.'],
  ['time', 'Time', 'History, patience and seasons.'],
  ['work', 'Work', 'Labour, craft and effort.'],
  ['treasure', 'Treasure', 'Wealth, finds and resources.'],
  ['lore', 'Lore', 'Stories, knowledge and memory.'],
  ['kin', 'Kin', 'Family, friends and belonging.'],
  ['liberty', 'Liberty', 'Freedom and self-rule.'],
].map(([id, name, blurb]) => ({ id, name, blurb }));

function defaultSeals() { return { version: 1, updatedAt: new Date().toISOString(), list: DEFAULT_SEALS.map((s) => ({ ...s })) }; }

function migrate(db) {
  if (!db || typeof db !== 'object') return blankDB();
  if (!db.schema) {
    // v0 -> v1: fresh shape (v0.0.1 had no core store at all)
    const fresh = blankDB();
    fresh.schema = 1;
    Object.assign(fresh, db);
    db = fresh;
  }
  if (db.schema === 1) {
    db.seals = db.seals || defaultSeals();
    for (const k of ['accounts', 'answers', 'questions', 'replies', 'flags', 'blocks', 'notifications', 'messages', 'keeps', 'tasks', 'events']) {
      if (!Array.isArray(db[k])) db[k] = [];
    }
    if (!db.words || typeof db.words !== 'object') db.words = {};
    if (!db.idempotency || typeof db.idempotency !== 'object') db.idempotency = {};
    if (typeof db.seq !== 'number') db.seq = 1;
    db.schema = 2;
  }
  if (!db.seals || !Array.isArray(db.seals.list)) db.seals = defaultSeals();
  if (db.schema === 2) {
    // Sessions gain expiry: legacy digests become objects with a 30-day TTL.
    const exp = Date.now() + SESSION_TTL_MS;
    for (const a of db.accounts || []) {
      a.sessionHashes = (a.sessionHashes || []).map((s) =>
        typeof s === 'string' ? { digest: s, createdAt: nowISO(), expiresAt: exp } : s);
      if (a.notifyReplies === undefined) a.notifyReplies = true;
    }
    db.schema = 3;
  }
  if (db.schema === 3) {
    if (!db.butterfly || typeof db.butterfly !== 'object') db.butterfly = { configs: {}, rule: defaultDarksideRule() };
    if (!db.butterfly.configs) db.butterfly.configs = {};
    if (!db.butterfly.rule || !db.butterfly.rule.character) db.butterfly.rule = defaultDarksideRule();
    if (!Array.isArray(db.accords)) db.accords = [];
    for (const a of db.accounts || []) {
      if (!Array.isArray(a.guided)) a.guided = []; // wisp guidance already shown/dismissed
    }
    db.schema = 4;
  }
  if (db.schema === 4) {
    // Living world: genesis proposals, kin groups, kin bridges.
    if (!Array.isArray(db.proposals)) db.proposals = [];
    if (!Array.isArray(db.kin)) db.kin = [];
    if (!Array.isArray(db.bridges)) db.bridges = [];
    db.schema = 5;
  }
  db.schema = CORE_SCHEMA;
  return db;
}

function loadCore(dataDir) {
  fs.mkdirSync(dataDir, { recursive: true });
  try {
    const raw = fs.readFileSync(dataFile(dataDir), 'utf8');
    const db = migrate(JSON.parse(raw));
    return db;
  } catch { return blankDB(); }
}

function saveCore(dataDir, db) {
  fs.mkdirSync(dataDir, { recursive: true });
  const tmp = dataFile(dataDir) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(db, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, dataFile(dataDir));
}

function getSecret(dataDir) {
  const f = path.join(dataDir, SECRET_FILE);
  try {
    const s = fs.readFileSync(f, 'utf8').trim();
    if (s.length >= 32) return s;
  } catch {}
  const s = crypto.randomBytes(32).toString('hex');
  fs.writeFileSync(f, s + '\n', { mode: 0o600 });
  return s;
}

const hash = (s) => crypto.createHash('sha256').update(String(s)).digest('hex');
const newId = (db, prefix) => `${prefix}-${db.seq++}-${crypto.randomBytes(4).toString('hex')}`;
const nowISO = () => new Date().toISOString();

function logEvent(db, type, actorId, ref) {
  db.events.push({ id: newId(db, 'ev'), ts: Date.now(), type, actor: actorId || null, ref: ref || null });
  if (db.events.length > 5000) db.events.splice(0, db.events.length - 5000);
}

/* ---------- auth ---------- */
function authFromReq(db, req) {
  const h = req.headers.authorization || '';
  const bearer = h.startsWith('Bearer ') ? h.slice(7).trim() : '';
  const cookie = String(req.headers.cookie || '').split(';').map((c) => c.trim()).find((c) => c.startsWith('macksie_session='));
  const token = bearer || (cookie ? decodeURIComponent(cookie.slice('macksie_session='.length)) : '');
  if (!token) return null;
  const found = findSession(db, token);
  return found ? found.account : null;
}
function sessionAlive(s) { return s && (!s.expiresAt || Date.now() < s.expiresAt); }
function pruneSessions(account) {
  account.sessionHashes = (account.sessionHashes || []).filter(sessionAlive);
}
function findSession(db, token) {
  if (!token) return null;
  const digest = hash('session:' + token);
  for (const a of db.accounts) {
    if (a.status !== 'active') continue;
    const hit = (a.sessionHashes || []).find((s) => (typeof s === 'string' ? s === digest : s.digest === digest));
    if (hit && (typeof hit === 'string' || sessionAlive(hit))) return { account: a };
  }
  return null;
}
function mintSession(db, account, label) {
  const token = crypto.randomBytes(32).toString('base64url');
  account.sessionHashes = account.sessionHashes || [];
  pruneSessions(account);
  account.sessionHashes.push({ digest: hash('session:' + token), createdAt: nowISO(), expiresAt: Date.now() + SESSION_TTL_MS, label: String(label || '').slice(0, 40) || null });
  return token;
}
function currentTokenOf(db, req) {
  const h = req.headers.authorization || '';
  const bearer = h.startsWith('Bearer ') ? h.slice(7).trim() : '';
  if (bearer) return bearer;
  const cookie = String(req.headers.cookie || '').split(';').map((c) => c.trim()).find((c) => c.startsWith('macksie_session='));
  return cookie ? decodeURIComponent(cookie.slice('macksie_session='.length)) : '';
}
function revokeSession(db, account, token) {
  const digest = hash('session:' + token);
  const before = (account.sessionHashes || []).length;
  account.sessionHashes = (account.sessionHashes || []).filter((s) => (typeof s === 'string' ? s !== digest : s.digest !== digest));
  return before !== account.sessionHashes.length;
}
function listSessions(account, currentToken) {
  const cur = currentToken ? hash('session:' + currentToken) : null;
  pruneSessions(account);
  return (account.sessionHashes || []).map((s) => {
    const o = typeof s === 'string' ? { createdAt: null, expiresAt: null, label: null } : s;
    return { createdAt: o.createdAt, expiresAt: o.expiresAt, label: o.label || null, current: cur !== null && o.digest !== undefined && o.digest === cur };
  });
}
function rotateSession(db, account, currentToken) {
  revokeSession(db, account, currentToken);
  const token = mintSession(db, account, 'rotated');
  logEvent(db, 'session.rotated', account.id, null);
  return { code: 200, body: { ok: true, session: token, expiresAt: Date.now() + SESSION_TTL_MS } };
}

/* ---------- words: Unicode-aware validation, normalization, canonical IDs ---------- */
const CONTEXTS = ['love', 'teach', 'need'];
function validateWord(raw) {
  const display = String(raw == null ? '' : raw).normalize('NFC').trim();
  if (!display) return { error: 'Please give one word.' };
  // ONE WORD: no whitespace or control characters anywhere.
  if (/[\s\p{C}]/u.test(display)) return { error: 'One word only — no spaces.' };
  const norm = display.normalize('NFKC');
  if (norm.length < 1 || norm.length > 40) return { error: 'One word, 1–40 characters.' };
  if (!/\p{L}/u.test(norm)) return { error: 'The word must contain at least one letter.' };
  // Letters, marks, numbers, and a small set of word-internal connectors only.
  if (/[^\p{L}\p{M}\p{N}'’\-·]/u.test(norm)) return { error: 'Letters, numbers, hyphens and apostrophes only.' };
  return { display };
}
// Canonical hub ID: casefold + NFKC + strip word-internal connectors.
// 'Music', 'MUSIC' and 'music' share one hub; spelling variants stay listed.
function canonicalize(display) {
  return display.normalize('NFKC').toLowerCase()
    .replace(/[’']/g, '').replace(/[-·]/g, '')
    .normalize('NFKC');
}
function upsertHub(db, canonical) {
  if (!db.words[canonical]) {
    db.words[canonical] = { canonical, displays: {}, senses: [], note: null, createdAt: nowISO() };
  }
  return db.words[canonical];
}

/* ---------- shared visibility helpers (Pulse) ---------- */
function blockedPair(db, a, b) {
  if (!a || !b) return false;
  return db.blocks.some((x) =>
    (x.blockerId === a && x.blockedId === b) || (x.blockerId === b && x.blockedId === a));
}
function redFlagged(db, type, id) {
  return db.flags.some((f) => f.targetType === type && f.targetId === id && f.level === 'red');
}
function isSoft(account) { return account && account.ageBand === 'soft'; }
// Ineligible for search/results: red-flagged, darkside-for-soft, blocked authors.
function eligible(db, viewer, item) {
  if (!item) return false;
  if (item.type === 'thread' || item.type === 'question') {
    if (redFlagged(db, 'question', item.id)) return false;
    if (item.darkside && isSoft(viewer)) return false;
    if (viewer && blockedPair(db, viewer.id, item.userId)) return false;
    return true;
  }
  if (item.type === 'account') {
    if (viewer && blockedPair(db, viewer.id, item.id)) return false;
    return true;
  }
  return true;
}
function publicAccount(a) {
  return { id: a.id, name: a.name, identity: a.identity || null, realm: isSoft(a) ? 'Soft' : 'Light', createdAt: a.createdAt };
}

/* ---------- seals ---------- */
function getSeals(db) {
  return { code: 200, body: { ok: true, version: db.seals.version, updatedAt: db.seals.updatedAt, seals: db.seals.list } };
}
function checkSeals(db, seals) {
  if (!Array.isArray(seals) || seals.length !== 3) return { error: 'Every public post needs exactly three Seals.' };
  const ids = seals.map((s) => String(s).trim().toLowerCase());
  if (new Set(ids).size !== 3) return { error: 'The three Seals must be three different Seals.' };
  const known = new Set(db.seals.list.map((s) => s.id));
  for (const id of ids) if (!known.has(id)) return { error: `Unknown Seal: ${id}.` };
  return { ids };
}
function updateSeals(db, account, list) {
  if (!Array.isArray(list) || list.length < 3 || list.length > 24) return { code: 422, body: { ok: false, error: 'Provide 3–24 Seals.' } };
  const seen = new Set();
  const clean = [];
  for (const s of list) {
    const id = String((s && s.id) || '').trim().toLowerCase().replace(/[^a-z0-9-]/g, '');
    const name = String((s && s.name) || '').trim().slice(0, 24);
    if (!id || !name || seen.has(id)) return { code: 422, body: { ok: false, error: 'Each Seal needs a unique id and a name.' } };
    seen.add(id);
    clean.push({ id, name, blurb: String((s && s.blurb) || '').trim().slice(0, 200) });
  }
  db.seals = { version: db.seals.version + 1, updatedAt: nowISO(), list: clean };
  logEvent(db, 'seals.updated', account.id, { version: db.seals.version });
  return { code: 200, body: { ok: true, version: db.seals.version, seals: db.seals.list } };
}

/* ---------- accounts + onboarding ---------- */
const IDENTITIES = ['knight', 'dame', 'troll'];
function createAccount(db, data, ip, ctx) {
  const name = String(data.name || '').trim().slice(0, 40);
  const email = String(data.email || '').trim().toLowerCase();
  if (name.length < 1) return { code: 422, body: { ok: false, error: 'Tell us your name.' } };
  if (!ctx.validEmail(email)) return { code: 422, body: { ok: false, error: 'Please enter a valid email address.' } };
  const identity = String(data.identity || '').trim().toLowerCase();
  if (identity && !IDENTITIES.includes(identity)) return { code: 422, body: { ok: false, error: 'Identity must be Knight, Dame, or Troll.' } };
  const ageBand = String(data.ageBand || 'adult').trim().toLowerCase();
  if (!['adult', 'soft'].includes(ageBand)) return { code: 422, body: { ok: false, error: 'ageBand must be adult or soft.' } };
  const existing = db.accounts.find((a) => a.email === email);
  if (existing && existing.status === 'active') return { code: 409, body: { ok: false, error: 'That address already has an account. Ask for a fresh sign-in link.' } };
  const token = crypto.randomBytes(32).toString('base64url');
  const rec = existing || { id: newId(db, 'acct'), email, createdAt: nowISO() };
  Object.assign(rec, {
    name, email, identity: identity || null, ageBand,
    status: 'pending', confirmTokenHash: hash('confirm:' + token),
    confirmExpires: Date.now() + 48 * 3600 * 1000,
    routingConsent: false, notifyReplies: rec.notifyReplies !== undefined ? rec.notifyReplies : true, architect: { skills: [], interests: [], available: false },
    sessionHashes: rec.sessionHashes || [], updatedAt: nowISO(),
  });
  if (!existing) db.accounts.push(rec);
  logEvent(db, 'account.created', rec.id, null);
  const url = `${ctx.baseUrl}/api/v1/accounts/confirm?token=${encodeURIComponent(token)}`;
  const mails = [{ to: email, subject: 'Confirm your Macksie account', text: `Hello ${name},\n\nConfirm your Macksie account (Manor key):\n${url}\n\nThis link expires in 48 hours. If you did not ask for this, ignore this email.\n\n— Macksie Dispatch` }];
  const out = { code: 201, body: { ok: true, status: 'pending', message: 'Confirm your account from your inbox to receive your Manor key.' }, mails };
  if (!ctx.smtpConfigured) out.body.devConfirmUrl = url;
  return out;
}
function confirmAccount(db, token) {
  const rec = db.accounts.find((a) => a.confirmTokenHash && a.confirmTokenHash === hash('confirm:' + String(token || '')));
  if (!rec) return { code: 404, body: { ok: false, error: 'That link is not recognised.' } };
  if (Date.now() > rec.confirmExpires) return { code: 410, body: { ok: false, error: 'That link has expired. Ask for a fresh one.' } };
  rec.status = 'active'; rec.confirmedAt = nowISO(); rec.confirmTokenHash = null; rec.updatedAt = nowISO();
  const session = mintSession(db, rec);
  logEvent(db, 'account.confirmed', rec.id, null);
  return { code: 200, body: { ok: true, session, account: publicAccount(rec), onboarding: onboardingStatus(db, rec).body } };
}
function onboardingStatus(db, account) {
  const mine = db.answers.filter((a) => a.userId === account.id);
  const words = CONTEXTS.every((c) => mine.some((a) => a.context === c));
  const questions = db.questions.filter((q) => q.userId === account.id).length;
  return { code: 200, body: { ok: true, words: { done: words, love: !!mine.find((a) => a.context === 'love'), teach: !!mine.find((a) => a.context === 'teach'), need: !!mine.find((a) => a.context === 'need') }, questions: { count: questions, needed: 3, done: questions >= 3 }, done: words && questions >= 3 } };
}
function myWords(db, account) {
  const mine = db.answers.filter((a) => a.userId === account.id);
  const out = {};
  for (const c of CONTEXTS) {
    const a = mine.find((x) => x.context === c);
    if (a) out[c] = { display: a.display, canonical: a.canonical, published: a.published, updatedAt: a.updatedAt };
  }
  return { code: 200, body: { ok: true, words: out } };
}
function setWords(db, account, data) {
  const publish = data.publish === true; // explicit consent only; default private
  const out = {};
  for (const c of CONTEXTS) {
    const v = validateWord(data[c]);
    if (v.error) return { code: 422, body: { ok: false, error: `${c.toUpperCase()}: ${v.error}` } };
    const canonical = canonicalize(v.display);
    if (!canonical) return { code: 422, body: { ok: false, error: `${c.toUpperCase()}: that word has no usable form.` } };
    out[c] = { display: v.display, canonical };
  }
  for (const c of CONTEXTS) {
    const hub = upsertHub(db, out[c].canonical);
    hub.displays[out[c].display] = (hub.displays[out[c].display] || 0) + 1;
    let ans = db.answers.find((a) => a.userId === account.id && a.context === c);
    if (!ans) {
      ans = { id: newId(db, 'ans'), userId: account.id, context: c, history: [], createdAt: nowISO() };
      db.answers.push(ans);
    } else {
      ans.history.push({ display: ans.display, canonical: ans.canonical, published: ans.published, at: ans.updatedAt });
    }
    ans.display = out[c].display; ans.canonical = out[c].canonical;
    ans.published = publish; ans.updatedAt = nowISO();
    logEvent(db, 'words.set', account.id, { context: c, canonical: out[c].canonical, published: publish });
  }
  return { code: 200, body: { ok: true, published: publish, words: out, message: publish ? 'Your three words are on the shared hubs.' : 'Saved privately. Publish them whenever you choose.' } };
}
function hubMembers(db, canonical, viewer) {
  const result = { love: [], teach: [], need: [] };
  for (const a of db.answers.filter((x) => x.canonical === canonical && x.published)) {
    const acct = db.accounts.find((x) => x.id === a.userId);
    if (!acct || acct.status !== 'active') continue;
    if (viewer && blockedPair(db, viewer.id, acct.id)) continue;
    result[a.context].push({ user: publicAccount(acct), display: a.display, at: a.updatedAt });
  }
  return result;
}
function getHub(db, canonicalRaw, viewer) {
  const canonical = canonicalize(String(canonicalRaw || ''));
  const hub = db.words[canonical];
  if (!hub) return { code: 404, body: { ok: false, error: 'No hub for that word yet.' } };
  const members = hubMembers(db, canonical, viewer);
  const threads = db.questions
    .filter((q) => q.publicConsent && q.status === 'open' && eligible(db, viewer, { type: 'question', ...q }) && threadWords(q).includes(canonical))
    .map((q) => ({ id: q.id, text: q.text, seals: q.seals }));
  return { code: 200, body: { ok: true, hub: { canonical, displays: hub.displays, senses: hub.senses, note: hub.note, members, threads } } };
}
function findWords(db, q, viewer) {
  const needle = canonicalize(String(q || ''));
  const hits = Object.values(db.words)
    .filter((h) => h.canonical.includes(needle))
    .slice(0, 20)
    .map((h) => ({ canonical: h.canonical, displays: h.displays, counts: countContexts(db, h.canonical, viewer) }));
  return { code: 200, body: { ok: true, words: hits } };
}
function countContexts(db, canonical, viewer) {
  const m = hubMembers(db, canonical, viewer);
  return { love: m.love.length, teach: m.teach.length, need: m.need.length };
}
// Words inside a question's text: normalized tokens of length >= 3 that have hubs.
function threadWords(q) {
  const toks = String(q.text || '').normalize('NFKC').toLowerCase().split(/[^\p{L}\p{N}]+/u).filter((t) => t.length >= 3);
  return [...new Set(toks.map(canonicalize).filter(Boolean))];
}

/* ---------- questions + threads + replies ---------- */
function replyAddress(dataDir, qid) {
  const secret = getSecret(dataDir);
  const sig = crypto.createHmac('sha256', secret).update('reply:' + qid).digest('hex').slice(0, 16);
  return `q-${qid}-${sig}`;
}
function parseReplyAddress(addr) {
  const m = String(addr || '').trim().toLowerCase().match(/^q-([a-z]+-[0-9]+-[0-9a-f]+)-([0-9a-f]{16})(@|$)/);
  return m ? { qid: m[1], sig: m[2] } : null;
}
function checkIdem(db, account, key, summary) {
  if (!key) return null;
  const k = `${account.id}:${String(key).slice(0, 80)}`;
  if (db.idempotency[k]) return db.idempotency[k];
  db.idempotency[k] = summary;
  return null;
}
function askQuestion(db, dataDir, account, data) {
  const text = String(data.text || '').trim().replace(/\s+/g, ' ');
  if (text.length < 3 || text.length > 500) return { code: 422, body: { ok: false, error: 'Questions are 3–500 characters.' } };
  if (data.publicConsent !== true) return { code: 422, body: { ok: false, error: 'Public questions need your explicit public consent.' } };
  const sc = checkSeals(db, data.seals);
  if (sc.error) return { code: 422, body: { ok: false, error: sc.error } };
  const st = onboardingStatus(db, account).body;
  if (!st.words.done) return { code: 422, body: { ok: false, error: 'Answer your three words first.' } };
  const mine = db.questions.filter((q) => q.userId === account.id).length;
  if (mine >= 3 && !st.done) return { code: 422, body: { ok: false, error: 'Three questions each to begin.' } };
  if (data.key) {
    const prior = checkIdem(db, account, data.key, null);
    if (prior && prior.kind === 'question') {
      const q = db.questions.find((x) => x.id === prior.id);
      if (q) return { code: 200, body: { ok: true, duplicate: true, thread: serializeThread(db, q, account) } };
    }
  }
  const q = {
    id: newId(db, 'q'), userId: account.id, text, seals: sc.ids,
    publicConsent: true, status: 'open', darkside: false,
    createdAt: nowISO(), updatedAt: nowISO(),
  };
  q.replyAddr = replyAddress(dataDir, q.id);
  db.questions.push(q);
  if (data.key) db.idempotency[`${account.id}:${String(data.key).slice(0, 80)}`] = { kind: 'question', id: q.id };
  // Related existing discussions: shared hub words (recognition, never fabrication).
  const related = findRelated(db, q, account, 5).map((r) => r.id);
  logEvent(db, 'question.asked', account.id, { id: q.id, related });
  return { code: 201, body: { ok: true, thread: serializeThread(db, q, account), related } };
}
function findRelated(db, q, viewer, limit) {
  const words = new Set(threadWords(q));
  if (!words.size) return [];
  const scored = [];
  for (const other of db.questions) {
    if (other.id === q.id || !other.publicConsent || other.status !== 'open') continue;
    if (!eligible(db, viewer, { type: 'question', ...other })) continue;
    const ow = threadWords(other);
    const shared = ow.filter((w) => words.has(w) && db.words[w]);
    if (shared.length) scored.push({ q: other, shared: shared.length });
  }
  scored.sort((a, b) => b.shared - a.shared);
  return (limit ? scored.slice(0, limit) : scored).map((s) => s.q);
}
function serializeThread(db, q, viewer) {
  const author = db.accounts.find((a) => a.id === q.userId);
  const replies = db.replies
    .filter((r) => r.threadId === q.id)
    .filter((r) => {
      if (viewer && blockedPair(db, viewer.id, r.userId)) return false;
      return true;
    })
    .map((r) => {
      const ra = db.accounts.find((a) => a.id === r.userId);
      return { id: r.id, body: r.body, seals: r.seals, via: r.via, author: ra ? publicAccount(ra) : null, createdAt: r.createdAt };
    });
  return {
    id: q.id, text: q.text, seals: q.seals, status: q.status, darkside: q.darkside,
    author: author ? publicAccount(author) : null,
    replyAddr: viewer ? q.replyAddr : undefined,
    flags: { red: redFlagged(db, 'question', q.id) },
    replies, replyCount: replies.length, createdAt: q.createdAt,
  };
}
function myThreads(db, account) {
  const mine = db.questions.filter((q) => q.userId === account.id)
    .map((q) => serializeThread(db, q, account));
  return { code: 200, body: { ok: true, threads: mine } };
}
function getThread(db, qid, viewer) {
  const q = db.questions.find((x) => x.id === qid);
  if (!q || !q.publicConsent) return { code: 404, body: { ok: false, error: 'No such thread.' } };
  if (!eligible(db, viewer, { type: 'question', ...q })) return { code: 404, body: { ok: false, error: 'No such thread.' } };
  const related = findRelated(db, q, viewer, 5).map((r) => ({ id: r.id, text: r.text, seals: r.seals }));
  return { code: 200, body: { ok: true, thread: serializeThread(db, q, viewer), related } };
}
function replyToThread(db, account, qid, data, via, ctx) {
  const q = db.questions.find((x) => x.id === qid);
  if (!q || !q.publicConsent || q.status !== 'open') return { code: 404, body: { ok: false, error: 'No such open thread.' } };
  if (!eligible(db, account, { type: 'question', ...q })) return { code: 404, body: { ok: false, error: 'No such open thread.' } };
  const body = String(data.body || '').trim().replace(/\s+/g, ' ');
  if (body.length < 1 || body.length > 2000) return { code: 422, body: { ok: false, error: 'Replies are 1–2000 characters.' } };
  if (data.publicConsent !== true) return { code: 422, body: { ok: false, error: 'Thread replies are public. Your explicit public consent is required.' } };
  const sc = checkSeals(db, data.seals);
  if (sc.error) return { code: 422, body: { ok: false, error: sc.error } };
  if (data.key) {
    const prior = db.idempotency[`${account.id}:${String(data.key).slice(0, 80)}`];
    if (prior && prior.kind === 'reply') {
      const r = db.replies.find((x) => x.id === prior.id);
      if (r) return { code: 200, body: { ok: true, duplicate: true, reply: { id: r.id } } };
    }
  }
  const r = { id: newId(db, 'r'), threadId: q.id, userId: account.id, body, seals: sc.ids, publicConsent: true, via: via || 'web', createdAt: nowISO() };
  db.replies.push(r);
  q.updatedAt = nowISO();
  if (data.key) db.idempotency[`${account.id}:${String(data.key).slice(0, 80)}`] = { kind: 'reply', id: r.id };
  logEvent(db, 'thread.replied', account.id, { thread: q.id, id: r.id, via: r.via });
  const out = { code: 201, body: { ok: true, reply: { id: r.id, threadId: q.id } } };
  // Transactional reply notice to the thread author (never a campaign: one
  // recipient, one reply, opt-out via notifyReplies). Powers email exchange.
  const author = db.accounts.find((a) => a.id === q.userId);
  if (author && author.id !== account.id && author.status === 'active' && author.notifyReplies !== false && ctx && ctx.baseUrl) {
    out.mails = [{
      to: author.email,
      subject: `New reply to your question: ${q.text.slice(0, 60)}`,
      text: `Hello ${author.name},\n\n${account.name} replied to your public question:\n\n“${q.text}”\n\nReply:\n${body}\n\nAnswer by email: write to ${q.replyAddr} from this address with your three Seals and the word Publish, or open the thread:\n${ctx.baseUrl}/realm.html\n\nYou receive this because you asked the question. Turn notices off in your Manor (Kin → standing). No private messages are ever included here.`,
      threadId: q.id,
    }];
  }
  return out;
}

/* ---------- Pulse: flags, safety rules, notifications, blocks ---------- */
const FLAG_LEVELS = ['red', 'yellow', 'green'];
function reportFlag(db, reporter, data, ctx) {
  const level = String(data.level || '').trim().toLowerCase();
  if (!FLAG_LEVELS.includes(level)) return { code: 422, body: { ok: false, error: 'level must be red, yellow, or green.' } };
  const targetType = String((data.target && data.target.type) || data.targetType || '').trim().toLowerCase();
  const targetId = String((data.target && data.target.id) || data.targetId || '').trim();
  if (!['question', 'reply', 'account'].includes(targetType) || !targetId) {
    return { code: 422, body: { ok: false, error: 'Target needs a type (question, reply, account) and an id.' } };
  }
  const exists = targetType === 'question' ? db.questions.find((q) => q.id === targetId)
    : targetType === 'reply' ? db.replies.find((r) => r.id === targetId)
    : db.accounts.find((a) => a.id === targetId);
  if (!exists) return { code: 404, body: { ok: false, error: 'That target does not exist.' } };
  const reason = String(data.reason || '').trim().slice(0, 500);
  if (!reason) return { code: 422, body: { ok: false, error: 'Say why you are reporting this.' } };
  // Safety rules and expressive Seals are stored separately: flags live here,
  // seals live on the content. A flag never rewrites anyone's seals.
  const f = { id: newId(db, 'flag'), targetType, targetId, reporterId: reporter.id, level, reason, status: 'open', createdAt: nowISO() };
  db.flags.push(f);
  logEvent(db, 'pulse.flag', reporter.id, { id: f.id, level, targetType, targetId });
  const mails = [];
  const notes = [];
  const ack = { id: newId(db, 'note'), userId: reporter.id, kind: 'flag-ack', text: `Your ${level}-flag report is recorded (${f.id}). Thank you — a person will review serious reports.`, createdAt: nowISO(), read: false };
  db.notifications.push(ack); notes.push(ack);
  if (level === 'red') {
    // A red flag triggers a REAL application notification in the prototype.
    const sys = { id: newId(db, 'note'), userId: null, kind: 'red-flag', text: `RED FLAG ${f.id}: ${targetType} ${targetId} reported by ${reporter.id}: ${reason}`, createdAt: nowISO(), read: false };
    db.notifications.push(sys); notes.push(sys);
    mails.push({ to: ctx.notifyTo, subject: `[Macksie red-flag] ${targetType} ${targetId}`, text: `A red-flag report needs a person.\n\nReport: ${f.id}\nTarget: ${targetType} ${targetId}\nReporter: ${reporter.id} (${reporter.email})\nReason: ${reason}\nAt: ${f.createdAt}\n\nReview in the prototype via GET /api/v1/pulse/flags.` });
  }
  return { code: 201, body: { ok: true, flag: { id: f.id, level, status: f.status }, notifications: notes.map((n) => n.id) }, mails };
}
function listFlags(db) {
  return { code: 200, body: { ok: true, flags: db.flags.slice().reverse().slice(0, 200) } };
}
function setDarkside(db, account, qid, darkside) {
  const q = db.questions.find((x) => x.id === qid);
  if (!q) return { code: 404, body: { ok: false, error: 'No such thread.' } };
  q.darkside = darkside === true;
  logEvent(db, 'pulse.darkside', account.id, { id: qid, darkside: q.darkside });
  return { code: 200, body: { ok: true, id: qid, darkside: q.darkside } };
}
function listNotifications(db, account) {
  const mine = db.notifications.filter((n) => n.userId === account.id || n.userId === null);
  const visible = mine.filter((n) => {
    if (n.userId === null && n.kind === 'red-flag') return true; // prototype: shared watchboard
    return true;
  });
  return { code: 200, body: { ok: true, notifications: visible.slice().reverse().slice(0, 100) } };
}
function blockUser(db, account, userId) {
  const other = db.accounts.find((a) => a.id === userId);
  if (!other || other.id === account.id) return { code: 422, body: { ok: false, error: 'You cannot block that account.' } };
  if (!db.blocks.some((b) => b.blockerId === account.id && b.blockedId === other.id)) {
    db.blocks.push({ id: newId(db, 'blk'), blockerId: account.id, blockedId: other.id, createdAt: nowISO() });
    logEvent(db, 'pulse.block', account.id, { blocked: other.id });
  }
  return { code: 200, body: { ok: true, blocked: other.id } };
}
function unblockUser(db, account, userId) {
  db.blocks = db.blocks.filter((b) => !(b.blockerId === account.id && b.blockedId === userId));
  logEvent(db, 'pulse.unblock', account.id, { blocked: userId });
  return { code: 200, body: { ok: true, blocked: userId } };
}

/* ---------- Looking Glass search (safe by construction) ---------- */
function search(db, viewer, q, type) {
  const needle = String(q || '').normalize('NFKC').trim().toLowerCase();
  if (needle.length < 2) return { code: 422, body: { ok: false, error: 'Search for at least two characters.' } };
  const canon = canonicalize(needle);
  const out = { words: [], threads: [], questions: [] };
  if (!type || type === 'words' || type === 'all') {
    out.words = Object.values(db.words)
      .filter((h) => h.canonical.includes(canon))
      .slice(0, 20)
      .map((h) => ({ type: 'fact', kind: 'word', canonical: h.canonical, displays: h.displays, counts: countContexts(db, h.canonical, viewer) }));
  }
  if (!type || type === 'threads' || type === 'questions' || type === 'all') {
    const hits = db.questions.filter((x) =>
      x.publicConsent && x.status === 'open' &&
      x.text.toLowerCase().includes(needle) &&
      eligible(db, viewer, { type: 'question', ...x }));
    out.threads = hits.slice(0, 20).map((x) => {
      const author = db.accounts.find((a) => a.id === x.userId);
      // Facts vs opinions vs questions: threads are questions; replies are opinions.
      return { type: 'question', kind: 'thread', id: x.id, text: x.text, seals: x.seals, author: author ? publicAccount(author) : null, replyCount: db.replies.filter((r) => r.threadId === x.id).length };
    });
  }
  return { code: 200, body: { ok: true, query: needle, ...out, safeSearch: isSoft(viewer) ? 'strict' : 'standard' } };
}

/* ---------- Keeps ---------- */
function createKeep(db, account, data) {
  const name = String(data.name || '').trim().slice(0, 60);
  if (name.length < 2) return { code: 422, body: { ok: false, error: 'Name your Keep.' } };
  const ids = Array.isArray(data.threadIds) ? [...new Set(data.threadIds.map(String))].slice(0, 50) : [];
  for (const id of ids) {
    const q = db.questions.find((x) => x.id === id);
    if (!q || !q.publicConsent) return { code: 422, body: { ok: false, error: `Thread ${id} cannot join a Keep.` } };
    if (!eligible(db, account, { type: 'question', ...q })) return { code: 422, body: { ok: false, error: `Thread ${id} cannot join a Keep.` } };
  }
  const keep = { id: newId(db, 'keep'), name, keeperId: account.id, stewardId: null, threadIds: ids, createdAt: nowISO(), updatedAt: nowISO() };
  db.keeps.push(keep);
  logEvent(db, 'keep.created', account.id, { id: keep.id, name });
  return { code: 201, body: { ok: true, keep } };
}
function keepAddThread(db, account, keepId, threadId) {
  const keep = db.keeps.find((k) => k.id === keepId);
  if (!keep) return { code: 404, body: { ok: false, error: 'No such Keep.' } };
  // Keepers organize their space; Pulse rules still apply to everything inside.
  const steward = keep.stewardId || keep.keeperId;
  if (steward !== account.id) return { code: 403, body: { ok: false, error: 'Only the Keeper (or accepting steward) organizes this Keep.' } };
  const q = db.questions.find((x) => x.id === threadId);
  if (!q || !q.publicConsent) return { code: 422, body: { ok: false, error: 'That thread cannot join a Keep.' } };
  if (!eligible(db, account, { type: 'question', ...q })) return { code: 422, body: { ok: false, error: 'That thread cannot join a Keep.' } };
  if (!keep.threadIds.includes(threadId)) keep.threadIds.push(threadId);
  keep.updatedAt = nowISO();
  logEvent(db, 'keep.threadAdded', account.id, { keep: keepId, thread: threadId });
  return { code: 200, body: { ok: true, keep } };
}
function listKeeps(db, viewer) {
  const keeps = db.keeps.map((k) => {
    const keeper = db.accounts.find((a) => a.id === k.keeperId);
    const threads = k.threadIds
      .map((id) => db.questions.find((x) => x.id === id))
      .filter((x) => x && x.publicConsent && eligible(db, viewer, { type: 'question', ...x }))
      .map((x) => ({ id: x.id, text: x.text, seals: x.seals }));
    return { id: k.id, name: k.name, keeper: keeper ? publicAccount(keeper) : null, threads, createdAt: k.createdAt };
  });
  return { code: 200, body: { ok: true, keeps } };
}

/* ---------- Dispatch: private messages + public-reply-by-email adapter ---------- */
function sendMessage(db, from, data) {
  const toId = String(data.to || data.toAccountId || '').trim();
  const to = db.accounts.find((a) => a.id === toId && a.status === 'active');
  if (!to) return { code: 404, body: { ok: false, error: 'No such recipient.' } };
  if (blockedPair(db, from.id, to.id)) return { code: 403, body: { ok: false, error: 'That conversation is closed.' } };
  const body = String(data.body || '').trim();
  if (body.length < 1 || body.length > 2000) return { code: 422, body: { ok: false, error: 'Messages are 1–2000 characters.' } };
  if (data.key) {
    const prior = db.idempotency[`${from.id}:${String(data.key).slice(0, 80)}`];
    if (prior && prior.kind === 'message') return { code: 200, body: { ok: true, duplicate: true, message: { id: prior.id } } };
  }
  // Private by design: messages carry no seals, no public consent, and are
  // never readable through thread or search endpoints.
  const m = { id: newId(db, 'msg'), fromId: from.id, toId: to.id, body, public: false, createdAt: nowISO() };
  db.messages.push(m);
  if (data.key) db.idempotency[`${from.id}:${String(data.key).slice(0, 80)}`] = { kind: 'message', id: m.id };
  const note = { id: newId(db, 'note'), userId: to.id, kind: 'dispatch', text: `New private message from ${from.name}.`, createdAt: nowISO(), read: false };
  db.notifications.push(note);
  logEvent(db, 'dispatch.sent', from.id, { id: m.id, to: to.id });
  return { code: 201, body: { ok: true, message: { id: m.id } } };
}
function listConversations(db, account) {
  const peers = new Map();
  for (const m of db.messages) {
    if (m.fromId !== account.id && m.toId !== account.id) continue;
    const peerId = m.fromId === account.id ? m.toId : m.fromId;
    if (blockedPair(db, account.id, peerId)) continue; // mutual invisibility
    const cur = peers.get(peerId);
    if (!cur || cur.at < m.createdAt) peers.set(peerId, { peerId, at: m.createdAt, preview: m.body.slice(0, 80) });
  }
  const convos = [...peers.values()].map((c) => {
    const peer = db.accounts.find((a) => a.id === c.peerId);
    return { ...c, peer: peer ? publicAccount(peer) : null };
  });
  return { code: 200, body: { ok: true, conversations: convos } };
}
function readConversation(db, account, peerId) {
  const peer = db.accounts.find((a) => a.id === peerId);
  if (!peer) return { code: 404, body: { ok: false, error: 'No such account.' } };
  if (blockedPair(db, account.id, peerId)) return { code: 403, body: { ok: false, error: 'That conversation is closed.' } };
  const msgs = db.messages
    .filter((m) => (m.fromId === account.id && m.toId === peerId) || (m.fromId === peerId && m.toId === account.id))
    .map((m) => ({ id: m.id, from: m.fromId === account.id ? 'me' : 'them', body: m.body, createdAt: m.createdAt }));
  return { code: 200, body: { ok: true, peer: publicAccount(peer), messages: msgs } };
}
// Simulated inbound email (development adapter). A real MTA integration posts
// here after verifying SPF/DKIM; see docs/EMAIL-REPUTATION.md + docs/DISPATCH-ADAPTER.md.
function inboundEmail(db, dataDir, data, ctx) {
  const parsed = parseReplyAddress(data.to);
  const fromEmail = String(data.from || data.fromEmail || '').trim().toLowerCase();
  const body = String(data.body || data.text || '').trim();
  const key = String(data.key || data.idempotencyKey || '').trim().slice(0, 80);
  if (!parsed) {
    // Ordinary personal email: NEVER published. Held, not posted anywhere.
    logEvent(db, 'dispatch.unroutable', null, { to: String(data.to || '').slice(0, 80) });
    return { code: 202, body: { ok: true, held: true, message: 'Address not recognised. Nothing was published; a person can review the held mail.' } };
  }
  const secret = getSecret(dataDir);
  const expect = crypto.createHmac('sha256', secret).update('reply:' + parsed.qid).digest('hex').slice(0, 16);
  if (expect !== parsed.sig) return { code: 403, body: { ok: false, error: 'That reply address is not valid.' } };
  const sender = db.accounts.find((a) => a.email === fromEmail && a.status === 'active');
  if (!sender) return { code: 403, body: { ok: false, error: 'The sender address has no active Macksie account.' } };
  if (key) {
    const prior = db.idempotency[`${sender.id}:${key}`];
    if (prior && prior.kind === 'reply') return { code: 200, body: { ok: true, duplicate: true, reply: { id: prior.id } } };
  }
  const r = replyToThread(db, sender, parsed.qid, { body, seals: data.seals, publicConsent: data.publicConsent, key: key || undefined }, 'email', ctx);
  return r;
}

/* ---------- Foundry: tasks + opt-in Architect matching ---------- */
function setArchitectProfile(db, account, data) {
  const clean = (v) => [...new Set((Array.isArray(v) ? v : []).map((s) => String(s).trim().slice(0, 40)).filter(Boolean))].slice(0, 20);
  account.architect = { skills: clean(data.skills), interests: clean(data.interests), available: data.available === true };
  account.updatedAt = nowISO();
  logEvent(db, 'architect.profile', account.id, { available: account.architect.available });
  return { code: 200, body: { ok: true, architect: account.architect } };
}
function createTask(db, account, data) {
  const title = String(data.title || '').trim().slice(0, 120);
  const description = String(data.description || '').trim().slice(0, 2000);
  if (title.length < 4) return { code: 422, body: { ok: false, error: 'Describe the work in a few words at least.' } };
  const skills = [...new Set((Array.isArray(data.skillsNeeded) ? data.skillsNeeded : []).map((s) => String(s).trim().slice(0, 40)).filter(Boolean))].slice(0, 10);
  const t = { id: newId(db, 'task'), title, description, skillsNeeded: skills, createdBy: account.id, status: 'open', assigneeId: null, createdAt: nowISO(), updatedAt: nowISO() };
  db.tasks.push(t);
  logEvent(db, 'task.created', account.id, { id: t.id, origin: data.origin || 'person' });
  return { code: 201, body: { ok: true, task: t } };
}
function listTasks(db) {
  return { code: 200, body: { ok: true, tasks: db.tasks.slice().reverse().slice(0, 200) } };
}
function suggestedTasks(db, account) {
  if (!account.architect || !account.architect.available) return { code: 200, body: { ok: true, tasks: [], message: 'Opt in as an available Architect to receive suggestions.' } };
  const mine = new Set([...account.architect.skills, ...account.architect.interests].map((s) => s.toLowerCase()));
  const scored = db.tasks
    .filter((t) => t.status === 'open' && !t.assigneeId)
    .map((t) => ({ t, overlap: t.skillsNeeded.filter((s) => mine.has(s.toLowerCase())).length }))
    .filter((x) => x.overlap > 0)
    .sort((a, b) => b.overlap - a.overlap)
    .map((x) => ({ ...x.t, match: x.overlap }));
  return { code: 200, body: { ok: true, tasks: scored } };
}
function taskAction(db, account, taskId, action) {
  const t = db.tasks.find((x) => x.id === taskId);
  if (!t) return { code: 404, body: { ok: false, error: 'No such task.' } };
  if (action === 'accept') {
    if (t.status !== 'open' || t.assigneeId) return { code: 409, body: { ok: false, error: 'That task is already taken.' } };
    if (!account.architect || !account.architect.available) return { code: 403, body: { ok: false, error: 'Opt in as an available Architect first.' } };
    // Accepting a task never grants production privileges or deploys code.
    t.assigneeId = account.id; t.status = 'claimed'; t.updatedAt = nowISO();
  } else if (action === 'decline') {
    if (t.assigneeId !== account.id) return { code: 403, body: { ok: false, error: 'Only the assignee can decline.' } };
    t.assigneeId = null; t.status = 'open'; t.updatedAt = nowISO();
  } else if (action === 'complete') {
    if (t.assigneeId !== account.id) return { code: 403, body: { ok: false, error: 'Only the assignee can complete.' } };
    t.status = 'done'; t.updatedAt = nowISO();
  } else return { code: 422, body: { ok: false, error: 'action must be accept, decline, or complete.' } };
  logEvent(db, 'task.' + action, account.id, { id: t.id });
  return { code: 200, body: { ok: true, task: t } };
}

/* ---------- Black Hole: onboarding engine, gaps, routing ---------- */
function gaps(db, viewer) {
  const unanswered = db.questions
    .filter((q) => q.publicConsent && q.status === 'open' && eligible(db, viewer, { type: 'question', ...q }))
    .filter((q) => !db.replies.some((r) => r.threadId === q.id))
    .slice(0, 50)
    .map((q) => ({ id: q.id, text: q.text, seals: q.seals }));
  // Knowledge gaps: NEED contexts with nobody offering TEACH on the same hub.
  const needy = {};
  for (const a of db.answers.filter((x) => x.published)) {
    const m = hubMembers(db, a.canonical, viewer);
    if (m.need.length && !m.teach.length) needy[a.canonical] = { canonical: a.canonical, need: m.need.length, teach: 0 };
  }
  return { code: 200, body: { ok: true, unanswered, knowledgeGaps: Object.values(needy).slice(0, 50) } };
}
function route(db, viewer, qid) {
  const q = db.questions.find((x) => x.id === qid);
  if (!q || !q.publicConsent) return { code: 404, body: { ok: false, error: 'No such thread.' } };
  const words = new Set(threadWords(q).filter((w) => db.words[w]));
  const candidates = [];
  for (const a of db.accounts) {
    if (a.id === q.userId || a.status !== 'active' || !a.routingConsent) continue;
    if (viewer && blockedPair(db, viewer.id, a.id)) continue;
    const mine = db.answers.filter((x) => x.userId === a.id && x.published && words.has(x.canonical));
    if (mine.length) candidates.push({ user: publicAccount(a), shared: mine.map((m) => ({ context: m.context, canonical: m.canonical, display: m.display })) });
  }
  // Routing proposes consenting participants only; Dispatch carries the invite.
  // Nothing here fabricates engagement.
  return { code: 200, body: { ok: true, thread: qid, candidates: candidates.slice(0, 20) } };
}
function setRouting(db, account, allow) {
  account.routingConsent = allow === true;
  account.updatedAt = nowISO();
  logEvent(db, 'routing.consent', account.id, { allow: account.routingConsent });
  return { code: 200, body: { ok: true, routingConsent: account.routingConsent } };
}

/* ---------- Metamorphosis: butterfly config, dark side, accords, world ----------
   The butterfly is expressive appearance only. Safety lives in Pulse
   (eligible(), flags, blocks, age bands) and is never overridden by seals,
   character, or configuration. */
const Butterfly = require('./public/butterfly.js');

function knownSealIds(db) { return db.seals.list.map((s) => s.id); }
function darksideStatus(db, account, config) {
  const rule = (db.butterfly && db.butterfly.rule) || defaultDarksideRule();
  const match = config && config.character === rule.character &&
    config.seals.slice().sort().join(',') === rule.seals.slice().sort().join(',');
  const adult = account && account.ageBand !== 'soft' && account.status === 'active';
  const eligible = Boolean(adult && match); // children and teens (Soft) never pass
  const open = eligible && config.prefs && config.prefs.darksideOptIn === true;
  return { eligible, open, ruleVersion: rule.version };
}
function butterflySpecFor(db, account, config) {
  const g = Butterfly.generate({ character: config.character, ward: config.ward, seals: config.seals });
  if (g.error) return { error: g.error };
  const st = darksideStatus(db, account, config);
  return { spec: st.open ? Butterfly.darken(g.spec) : g.spec, darkside: st };
}
function getButterfly(db, account) {
  const saved = (db.butterfly && db.butterfly.configs[account.id]) || null;
  const config = saved ? saved.config : { character: account.identity && ['dame', 'knight', 'troll'].includes(account.identity) ? account.identity : 'dame', ward: 'hearth', seals: ['good', 'kin', 'lore'], prefs: { motion: 'full', simple: false, darksideOptIn: false } };
  const r = butterflySpecFor(db, account, config);
  if (r.error) return { code: 500, body: { ok: false, error: 'Stored configuration no longer validates. Save it anew.' } };
  return { code: 200, body: { ok: true, config, version: saved ? saved.version : 0, spec: r.spec, darkside: r.darkside, ruleVersion: ((db.butterfly && db.butterfly.rule) || {}).version || 1 } };
}
function setButterfly(db, account, data) {
  const v = Butterfly.validate({ character: data.character, ward: data.ward, seals: data.seals, prefs: data.prefs }, knownSealIds(db));
  if (v.error) return { code: 422, body: { ok: false, error: v.error } };
  // Appearance only: saving config never touches mail, knowledge,
  // conversations, work, or history — it writes one versioned record.
  const prev = (db.butterfly && db.butterfly.configs[account.id]) || null;
  const entry = { config: v.canonical, version: (prev ? prev.version : 0) + 1, updatedAt: nowISO() };
  db.butterfly.configs[account.id] = entry;
  logEvent(db, 'butterfly.saved', account.id, { version: entry.version });
  const r = butterflySpecFor(db, account, v.canonical);
  return { code: 200, body: { ok: true, config: v.canonical, version: entry.version, spec: r.spec, darkside: r.darkside } };
}
function getDarksideRule(db) {
  const rule = (db.butterfly && db.butterfly.rule) || defaultDarksideRule();
  return { code: 200, body: { ok: true, rule: { character: rule.character, seals: rule.seals, version: rule.version, note: rule.note, updatedAt: rule.updatedAt } } };
}
function setDarksideRule(db, account, data) {
  const character = String((data && data.character) || '').trim().toLowerCase();
  const seals = Array.isArray(data && data.seals) ? data.seals.map((s) => String(s).trim().toLowerCase()) : [];
  if (['dame', 'knight', 'troll'].indexOf(character) < 0) return { code: 422, body: { ok: false, error: 'Character must be Dame, Knight, or Troll.' } };
  if (seals.length !== 3 || new Set(seals).size !== 3) return { code: 422, body: { ok: false, error: 'Exactly three different Seals are required.' } };
  const known = knownSealIds(db);
  for (const s of seals) if (known.indexOf(s) < 0) return { code: 422, body: { ok: false, error: 'Unknown Seal: ' + s + '.' } };
  const prev = (db.butterfly && db.butterfly.rule) || defaultDarksideRule();
  db.butterfly.rule = { character, seals: seals.slice().sort(), version: prev.version + 1, note: String((data && data.note) || prev.note || '').slice(0, 200), updatedAt: nowISO() };
  logEvent(db, 'butterfly.rule', account.id, { version: db.butterfly.rule.version });
  return { code: 200, body: { ok: true, rule: db.butterfly.rule } };
}

/* Accords: open balanced discussion layered on threads. Polls record
   respondents' choices; they establish no fact, guilt, or judgment. */
function findAccord(db, id) { return (db.accords || []).find((a) => a.id === id); }
function serializeAccord(db, accord, viewer) {
  const q = db.questions.find((x) => x.id === accord.threadId);
  if (!q || !q.publicConsent) return null;
  if (viewer && !eligible(db, viewer, { type: 'question', ...q })) return null;
  if (!viewer && !eligible(db, null, { type: 'question', ...q })) return null;
  const author = db.accounts.find((a) => a.id === q.userId);
  const visible = (items) => (items || []).filter((it) => {
    const a = db.accounts.find((x) => x.id === it.authorId);
    if (!a || a.status !== 'active') return false;
    if (viewer && blockedPair(db, viewer.id, a.id)) return false;
    return true;
  }).map((it) => ({ ...it }));
  let poll = null;
  if (accord.poll) {
    const counts = accord.poll.options.map(() => 0);
    Object.values(accord.poll.votes || {}).forEach((i) => { if (counts[i] !== undefined) counts[i]++; });
    poll = {
      question: accord.poll.question,
      options: accord.poll.options.map((t, i) => ({ text: t, votes: counts[i] })),
      total: Object.keys(accord.poll.votes || {}).length,
      myVote: viewer && accord.poll.votes ? (accord.poll.votes[viewer.id] !== undefined ? accord.poll.votes[viewer.id] : null) : null,
    };
  }
  const founder = db.accounts.find((a) => a.id === accord.founderId);
  return {
    id: accord.id, thread: { id: q.id, text: q.text, seals: q.seals, author: author ? publicAccount(author) : null, replyCount: db.replies.filter((r) => r.threadId === q.id).length },
    founder: founder ? publicAccount(founder) : null,
    sources: visible(accord.sources), perspectives: visible(accord.perspectives),
    poll, createdAt: accord.createdAt,
  };
}
function createAccord(db, dataDir, account, data) {
  let q = null;
  if (data.threadId) {
    q = db.questions.find((x) => x.id === String(data.threadId));
    if (!q || !q.publicConsent) return { code: 404, body: { ok: false, error: 'No such thread.' } };
    if (!eligible(db, account, { type: 'question', ...q })) return { code: 404, body: { ok: false, error: 'No such thread.' } };
  } else {
    const r = askQuestion(db, dataDir, account, data); // same rules as any public post
    if (r.code >= 400) return r;
    q = db.questions.find((x) => x.id === r.body.thread.id);
  }
  const existing = (db.accords || []).find((a) => a.threadId === q.id);
  if (existing) {
    const s = serializeAccord(db, existing, account);
    return { code: 200, body: { ok: true, duplicate: true, accord: s } };
  }
  const accord = { id: newId(db, 'acc'), threadId: q.id, founderId: account.id, sources: [], perspectives: [], poll: null, createdAt: nowISO() };
  db.accords.push(accord);
  logEvent(db, 'accord.opened', account.id, { id: accord.id, thread: q.id });
  return { code: 201, body: { ok: true, accord: serializeAccord(db, accord, account) } };
}
function listAccords(db, viewer) {
  const out = [];
  for (const a of (db.accords || []).slice().reverse()) {
    const s = serializeAccord(db, a, viewer);
    if (s) out.push(s);
    if (out.length >= 50) break;
  }
  return { code: 200, body: { ok: true, accords: out } };
}
function accordWriteGuard(db, account, accordId) {
  const accord = findAccord(db, accordId);
  if (!accord) return { error: { code: 404, body: { ok: false, error: 'No such Accord.' } } };
  const q = db.questions.find((x) => x.id === accord.threadId);
  if (!q || !q.publicConsent || q.status !== 'open') return { error: { code: 404, body: { ok: false, error: 'That Accord is closed.' } } };
  if (!eligible(db, account, { type: 'question', ...q })) return { error: { code: 404, body: { ok: false, error: 'That Accord is closed.' } } };
  return { accord, q };
}
function accordAddSource(db, account, accordId, data) {
  const g = accordWriteGuard(db, account, accordId);
  if (g.error) return g.error;
  const title = String((data && data.title) || '').trim().slice(0, 120);
  const url = String((data && data.url) || '').trim().slice(0, 500);
  const note = String((data && data.note) || '').trim().slice(0, 200);
  if (title.length < 2) return { code: 422, body: { ok: false, error: 'Name the source.' } };
  if (url && !/^https?:\/\/[^\s]{4,}$/.test(url)) return { code: 422, body: { ok: false, error: 'Source links must be http(s) addresses.' } };
  g.accord.sources.push({ id: newId(db, 'src'), authorId: account.id, title, url: url || null, note: note || null, createdAt: nowISO() });
  logEvent(db, 'accord.sourced', account.id, { id: accordId });
  return { code: 201, body: { ok: true, accord: serializeAccord(db, g.accord, account) } };
}
function accordAddPerspective(db, account, accordId, data) {
  const g = accordWriteGuard(db, account, accordId);
  if (g.error) return g.error;
  const label = String((data && data.label) || '').trim().slice(0, 40);
  const text = String((data && data.text) || '').trim().slice(0, 500);
  if (label.length < 2) return { code: 422, body: { ok: false, error: 'Label the perspective.' } };
  if (text.length < 2) return { code: 422, body: { ok: false, error: 'Write the perspective.' } };
  // Perspectives are labelled opinions. Unfounded accusations about a person
  // are not facts here and never become facts by repetition.
  g.accord.perspectives.push({ id: newId(db, 'per'), authorId: account.id, kind: 'opinion', label, text, createdAt: nowISO() });
  logEvent(db, 'accord.perspective', account.id, { id: accordId });
  return { code: 201, body: { ok: true, accord: serializeAccord(db, g.accord, account) } };
}
function accordSetPoll(db, account, accordId, data) {
  const g = accordWriteGuard(db, account, accordId);
  if (g.error) return g.error;
  if (g.accord.founderId !== account.id) return { code: 403, body: { ok: false, error: 'Only the Accord founder sets the poll.' } };
  const question = String((data && data.question) || '').trim().slice(0, 140);
  const options = Array.isArray(data && data.options) ? [...new Set(data.options.map((o) => String(o).trim()).filter((o) => o.length >= 1 && o.length <= 60))].slice(0, 6) : [];
  if (question.length < 4) return { code: 422, body: { ok: false, error: 'Ask the poll question.' } };
  if (options.length < 2) return { code: 422, body: { ok: false, error: 'Offer two to six options.' } };
  g.accord.poll = { question, options, votes: (g.accord.poll && g.accord.poll.votes) || {}, updatedAt: nowISO() };
  logEvent(db, 'accord.polled', account.id, { id: accordId });
  return { code: 200, body: { ok: true, accord: serializeAccord(db, g.accord, account) } };
}
function accordVote(db, account, accordId, data) {
  const g = accordWriteGuard(db, account, accordId);
  if (g.error) return g.error;
  if (!g.accord.poll) return { code: 422, body: { ok: false, error: 'This Accord has no poll.' } };
  const idx = Number(data && data.option);
  if (!Number.isInteger(idx) || idx < 0 || idx >= g.accord.poll.options.length) return { code: 422, body: { ok: false, error: 'Choose one of the offered options.' } };
  g.accord.poll.votes[account.id] = idx; // one respondent, one recorded choice; changeable
  logEvent(db, 'accord.voted', account.id, { id: accordId });
  return { code: 200, body: { ok: true, accord: serializeAccord(db, g.accord, account) } };
}

/* World state: a small declarative renderer input, derived ONLY from real,
   permission-filtered objects and events. Nothing is invented; private
   messages never appear here. Handlers keyed by event id stay idempotent. */
// Internal log names mapped to the declarative world vocabulary.
const WORLD_EVENT_MAP = {
  'question.asked': 'question.published', 'thread.replied': 'thread.replied',
  'words.set': 'word.connected', 'keep.created': 'keep.created',
  'task.accept': 'architect.matched', 'task.complete': 'foundry.task.completed',
  'accord.opened': 'accord.opened', 'pulse.flag': 'pulse.flag.raised',
  'architect.profile': 'architect.profile',
};
function publicEvents(db, viewer, limit) {
  const out = [];
  const evs = (db.events || []).slice().reverse();
  for (const e of evs) {
    if (!WORLD_EVENT_MAP[e.type]) continue;
    if (e.actor && viewer && blockedPair(db, viewer.id, e.actor)) continue;
    const item = { id: e.id, ts: e.ts, type: WORLD_EVENT_MAP[e.type] };
    if (e.type === 'question.asked' || e.type === 'thread.replied' || e.type === 'accord.opened') {
      const qid = (e.ref && (e.ref.thread || e.ref.id)) || null;
      const q = qid && db.questions.find((x) => x.id === qid);
      if (!q || !q.publicConsent) continue;
      if (!eligible(db, viewer, { type: 'question', ...q })) continue;
      item.threadId = q.id; item.text = q.text;
    } else if (e.type === 'keep.created') {
      const k = e.ref && db.keeps.find((x) => x.id === e.ref.id);
      if (!k) continue;
      item.keepId = k.id; item.name = k.name;
    } else if (e.type === 'task.accept' || e.type === 'task.complete') {
      const t = e.ref && db.tasks.find((x) => x.id === e.ref.id);
      if (!t) continue;
      item.taskId = t.id; item.title = t.title;
    }
    out.push(item);
    if (out.length >= (limit || 30)) break;
  }
  return out;
}
function worldState(db, viewer) {
  const keeps = (db.keeps || []).map((k) => {
    const threads = k.threadIds
      .map((id) => db.questions.find((x) => x.id === id))
      .filter((x) => x && x.publicConsent && eligible(db, viewer, { type: 'question', ...x }));
    return { id: k.id, name: k.name, rooms: threads.length };
  }).filter((k) => k.rooms > 0).slice(0, 20);
  const lights = Object.values(db.words || {})
    .map((h) => ({ canonical: h.canonical, souls: countContexts(db, h.canonical, viewer) }))
    .map((h) => ({ canonical: h.canonical, souls: h.souls.love + h.souls.teach + h.souls.need }))
    .filter((h) => h.souls > 0)
    .sort((a, b) => b.souls - a.souls).slice(0, 8);
  const buildings = (db.tasks || []).filter((t) => t.status === 'done').slice(-8).map((t) => ({ id: t.id, title: t.title }));
  const books = (db.questions || [])
    .filter((q) => q.publicConsent && q.status === 'open' && eligible(db, viewer, { type: 'question', ...q }))
    .slice(-10).reverse()
    .map((q) => ({ id: q.id, text: q.text, replies: db.replies.filter((r) => r.threadId === q.id).length }));
  // The wisp: your questions with a first reply from someone else, not yet
  // followed or dismissed. Real attention, never manufactured.
  let guidance = [];
  if (viewer) {
    const seen = new Set(viewer.guided || []);
    guidance = (db.questions || [])
      .filter((q) => q.userId === viewer.id && q.publicConsent && !seen.has(q.id) && eligible(db, viewer, { type: 'question', ...q }))
      .map((q) => {
        const others = db.replies.filter((r) => r.threadId === q.id && r.userId !== viewer.id && !(blockedPair(db, viewer.id, r.userId)));
        return others.length ? { threadId: q.id, text: q.text, replies: others.length, at: others[0].createdAt } : null;
      })
      .filter(Boolean).slice(0, 5);
  }
  return { code: 200, body: { ok: true, world: { doorways: keeps, lights, buildings, books, guidance, events: publicEvents(db, viewer, 30) } } };
}
function dismissGuidance(db, account, threadId) {
  account.guided = account.guided || [];
  const id = String(threadId || '');
  if (id && account.guided.indexOf(id) < 0) account.guided.push(id);
  return { code: 200, body: { ok: true, guided: account.guided } };
}
function markNotificationsRead(db, account, ids) {
  const set = new Set((Array.isArray(ids) ? ids : []).map(String));
  let n = 0;
  for (const note of db.notifications) {
    if (note.userId === account.id && set.has(note.id) && !note.read) { note.read = true; n++; }
  }
  return { code: 200, body: { ok: true, read: n } };
}

/* ---------- Genesis: the fixed foundation ----------
   The founding Charter lives OUTSIDE this database, at
   ~/macksie/docs/MACKSIE_CHARTER.md (Genesis Edition, 2026, fourteen
   articles, no seven-letter expansion). This record stores its hash,
   source, version, and provenance — never its text, and never a mutation
   route. There is deliberately NO setter: immutability by construction.
   The seven M-A-C-K-S-I-E inscriptions are NOT ratified; each letter is an
   explicit provisional placeholder, never invented canon. Mutable debate
   lives under /api/v1/accords (preserved alias) and /api/v1/proposals. */
const GENESIS = {
  source: '~/macksie/docs/MACKSIE_CHARTER.md',
  version: 'Genesis Edition — First proclaimed in 2026',
  hash: 'c57c40c00fb88db54472d1c82d39a5decc269307e65298b005577222e35c9989',
  hashSidecar: '~/macksie/docs/MACKSIE_CHARTER.sha256',
  articles: 14,
  letters: ['M', 'A', 'C', 'K', 'S', 'I', 'E'].map((letter) => ({
    letter, status: 'pending',
    inscription: null,
    note: 'No canonical seven-letter inscription has been ratified. This stone awaits its approved text.',
  })),
  provenance: 'First proclaimed by Maxwell. Open to every future keeper. 2026.',
};
function getGenesis() {
  return { code: 200, body: { ok: true, genesis: JSON.parse(JSON.stringify(GENESIS)) } };
}
function listProposals(db, viewer) {
  const out = (db.proposals || []).slice().reverse().slice(0, 100).map((p) => {
    const author = db.accounts.find((a) => a.id === p.authorId);
    if (viewer && author && blockedPair(db, viewer.id, author.id)) return null;
    return { id: p.id, text: p.text, seals: p.seals, author: author ? publicAccount(author) : null, genesisVersion: GENESIS.version, createdAt: p.createdAt };
  }).filter(Boolean);
  return { code: 200, body: { ok: true, proposals: out } };
}
function createProposal(db, account, data) {
  const text = String(data.text || '').trim().replace(/\s+/g, ' ');
  if (text.length < 3 || text.length > 500) return { code: 422, body: { ok: false, error: 'Proposals are 3–500 characters.' } };
  if (data.publicConsent !== true) return { code: 422, body: { ok: false, error: 'Proposals are public records. Explicit public consent is required.' } };
  const sc = checkSeals(db, data.seals);
  if (sc.error) return { code: 422, body: { ok: false, error: sc.error } };
  const p = { id: newId(db, 'prop'), authorId: account.id, text, seals: sc.ids, publicConsent: true, createdAt: nowISO() };
  db.proposals.push(p);
  logEvent(db, 'genesis.proposed', account.id, { id: p.id });
  return { code: 201, body: { ok: true, proposal: { id: p.id, text: p.text, seals: p.seals } } };
}

/* ---------- Kin: self-growing communities ----------
   Three people form Kin. Kin groups form consensual Bridges. Three bridged
   groups may form a Fellowship. Local norms are display-only, narrowly
   scoped, and can never override core privacy, age, safety, or data
   protections — Pulse still applies everywhere. No secret rulers: founders
   hold no authority beyond creating the record. */
function kinPublic(db, g) {
  return {
    id: g.id, name: g.name, formed: g.members.length >= 3,
    members: g.members.map((id) => { const a = db.accounts.find((x) => x.id === id); return a ? publicAccount(a) : null; }).filter(Boolean),
    norms: g.norms || null, createdAt: g.createdAt,
  };
}
function listKin(db) {
  return { code: 200, body: { ok: true, kin: (db.kin || []).map((g) => kinPublic(db, g)) } };
}
function createKin(db, account, data) {
  const name = String(data.name || '').trim().replace(/\s+/g, ' ');
  if (name.length < 2 || name.length > 40) return { code: 422, body: { ok: false, error: 'Kin names are 2–40 characters.' } };
  const g = { id: newId(db, 'kin'), name, founderId: account.id, members: [account.id], norms: null, createdAt: nowISO() };
  db.kin.push(g);
  logEvent(db, 'kin.gathered', account.id, { id: g.id });
  return { code: 201, body: { ok: true, kin: kinPublic(db, g) } };
}
function joinKin(db, account, id) {
  const g = (db.kin || []).find((x) => x.id === id);
  if (!g) return { code: 404, body: { ok: false, error: 'No such Kin.' } };
  if (!g.members.includes(account.id)) g.members.push(account.id);
  if (g.members.length === 3) logEvent(db, 'kin.formed', account.id, { id: g.id });
  return { code: 200, body: { ok: true, kin: kinPublic(db, g) } };
}
function leaveKin(db, account, id) {
  const g = (db.kin || []).find((x) => x.id === id);
  if (!g) return { code: 404, body: { ok: false, error: 'No such Kin.' } };
  g.members = g.members.filter((m) => m !== account.id);
  return { code: 200, body: { ok: true, kin: kinPublic(db, g) } };
}
function setKinNorms(db, account, id, data) {
  const g = (db.kin || []).find((x) => x.id === id);
  if (!g) return { code: 404, body: { ok: false, error: 'No such Kin.' } };
  if (g.founderId !== account.id) return { code: 403, body: { ok: false, error: 'Only the founder records norms, and norms never override core protections.' } };
  const text = String(data.text || '').trim();
  if (text && text.length > 500) return { code: 422, body: { ok: false, error: 'Norms fit in 500 characters.' } };
  g.norms = text || null;
  return { code: 200, body: { ok: true, kin: kinPublic(db, g) } };
}
function proposeBridge(db, account, data) {
  const from = (db.kin || []).find((x) => x.id === String(data.fromKin || ''));
  const to = (db.kin || []).find((x) => x.id === String(data.toKin || ''));
  if (!from || !to) return { code: 404, body: { ok: false, error: 'Both Kin must exist.' } };
  if (from.id === to.id) return { code: 422, body: { ok: false, error: 'A Kin cannot bridge to itself.' } };
  if (!from.members.includes(account.id)) return { code: 403, body: { ok: false, error: 'Only a member proposes for their Kin.' } };
  const dupe = (db.bridges || []).find((b) =>
    (b.fromKin === from.id && b.toKin === to.id) || (b.fromKin === to.id && b.toKin === from.id));
  if (dupe) return { code: 200, body: { ok: true, duplicate: true, bridge: dupe } };
  const b = { id: newId(db, 'brg'), fromKin: from.id, toKin: to.id, status: 'proposed', proposedBy: account.id, createdAt: nowISO() };
  db.bridges.push(b);
  logEvent(db, 'bridge.proposed', account.id, { id: b.id });
  return { code: 201, body: { ok: true, bridge: b } };
}
function acceptBridge(db, account, id) {
  const b = (db.bridges || []).find((x) => x.id === id);
  if (!b) return { code: 404, body: { ok: false, error: 'No such Bridge proposal.' } };
  if (b.status !== 'proposed') return { code: 200, body: { ok: true, duplicate: true, bridge: b } };
  const to = (db.kin || []).find((x) => x.id === b.toKin);
  if (!to || !to.members.includes(account.id)) return { code: 403, body: { ok: false, error: 'A member of the other Kin accepts, by mutual agreement.' } };
  b.status = 'walked';
  b.acceptedBy = account.id;
  logEvent(db, 'bridge.walked', account.id, { id: b.id });
  return { code: 200, body: { ok: true, bridge: b } };
}
function listBridges(db) {
  return { code: 200, body: { ok: true, bridges: db.bridges || [] } };
}
function listFellowships(db) {
  // A Fellowship is three Kin groups joined pairwise by walked Bridges.
  const walked = (db.bridges || []).filter((b) => b.status === 'walked');
  const adj = {};
  for (const b of walked) {
    (adj[b.fromKin] = adj[b.fromKin] || new Set()).add(b.toKin);
    (adj[b.toKin] = adj[b.toKin] || new Set()).add(b.fromKin);
  }
  const ids = Object.keys(adj).sort();
  const out = [];
  for (let i = 0; i < ids.length; i++) for (let j = i + 1; j < ids.length; j++) for (let k = j + 1; k < ids.length; k++) {
    const [a, b, c] = [ids[i], ids[j], ids[k]];
    if (adj[a].has(b) && adj[b].has(c) && adj[a].has(c)) {
      const names = [a, b, c].map((id) => { const g = (db.kin || []).find((x) => x.id === id); return g ? g.name : id; });
      out.push({ kin: [a, b, c], names });
    }
  }
  return { code: 200, body: { ok: true, fellowships: out } };
}

module.exports = {
  CORE_SCHEMA, SESSION_TTL_MS, loadCore, saveCore, getSecret, authFromReq, mintSession,
  currentTokenOf, revokeSession, listSessions, rotateSession, findSession, sessionAlive,
  validateWord, canonicalize, onboardingStatus,
  getSeals, updateSeals, createAccount, confirmAccount, setWords, myWords, getHub, findWords,
  askQuestion, getThread, myThreads, replyToThread, findRelated,
  reportFlag, listFlags, setDarkside, listNotifications, blockUser, unblockUser,
  search, createKeep, keepAddThread, listKeeps,
  sendMessage, listConversations, readConversation, inboundEmail, replyAddress,
  setArchitectProfile, createTask, listTasks, suggestedTasks, taskAction,
  gaps, route, setRouting,
  getButterfly, setButterfly, getDarksideRule, setDarksideRule,
  createAccord, listAccords, accordAddSource, accordAddPerspective, accordSetPoll, accordVote,
  worldState, publicEvents, dismissGuidance, markNotificationsRead,
  GENESIS, getGenesis, listProposals, createProposal,
  listKin, createKin, joinKin, leaveKin, setKinNorms,
  proposeBridge, acceptBridge, listBridges, listFellowships,
};
