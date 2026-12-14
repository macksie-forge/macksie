'use strict';
/* PROOF — the fact-checking app, website face (app #35, founder order 2026-12-13).

   "People bring claims here. Together we find the proof and stamp the answer."

   THE LOOP: ASK (a claim is born GATHERING) → GATHER (evidence, each
   piece labelled by kind) → VOTE → STAMP → SETTLE (the Book of Proof)
   → REOPEN (new evidence; every stamp ever worn stays on the record).

   THE VOTE IS A TALLY POLL. A claim's poll lives in tally.json, asked
   by the house, and every vote is written by tally.js's own applyVote
   (one identity, one vote). This file keeps no votes. Voting stays
   shut until the claim has evidence — on this road and on Tally's own
   (tally.js asks `proofGate`). The claim's talk is the poll's talk on
   Tally's comment road: no second chat system.

   NO SOURCE, NO STAMP: a stamp must link key evidence on the claim.
   NO ALGORITHM: every list is time order; a "solid" mark is a count
   that never moves a piece. Nothing is ever deleted.

   Roundtable status is never self-assigned: only a keeper (a knight or
   dame, by their own hashed key — trolls.identify) stamps. A saved
   troll asks, brings evidence, marks and votes; a mask or a visitor
   reads. The website keeps its own claims in data/proof.json, as its
   own polls live in data/tally.json (the Rust Core keeps the members'). */

const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const Tally = require('./tally.js');

const SENTENCE = 'People bring claims here. Together we find the proof and stamp the answer.';
const KINDS = { original_source: 'Original source', news_report: 'News report', document: 'Document', photo: 'Photo', someones_post: "Someone's post" };
const VERDICTS = ['TRUE', 'FALSE', 'MIXED', 'UNPROVEN', 'OUTDATED'];
const DAY = 86400e3;
const MAX_CLAIM = 500, MAX_CONTEXT = 2000, MAX_NOTE = 1000, MAX_URL = 500, MAX_STAMP_NOTE = 500, MAX_KEYS = 10, MAX_CLAIMS = 5000, MAX_EVIDENCE = 500;

function file(dir) { return path.join(dir, 'proof.json'); }
function load(dir) {
  try { const d = JSON.parse(fs.readFileSync(file(dir), 'utf8')); if (Array.isArray(d.claims)) return d; } catch { /* a first run */ }
  return { claims: [] };
}
function save(dir, db) {
  const tmp = file(dir) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(db, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, file(dir));
}

const current = (c) => { const s = c.stamps[c.stamps.length - 1]; return s && !s.reopenedAt ? s : null; };

/* Evidence must carry a kind label, and a link or a few words. */
function buildEvidence(who, body, at) {
  const kind = String((body && body.kind) || '');
  if (!KINDS[kind]) return { error: "Label the evidence: original source, news report, document, photo, or someone's post." };
  const url = String((body && body.url) || '').trim();
  const note = String((body && body.note) || '').trim();
  if (url && (url.length > MAX_URL || !/^https?:\/\/\S+$/.test(url))) return { error: 'A link must start with http:// or https:// and have no spaces.' };
  if (note.length > MAX_NOTE) return { error: `The note must be at most ${MAX_NOTE} characters.` };
  if (!url && !note) return { error: 'Evidence needs a link or a few words about where it is from.' };
  return { evidence: { id: crypto.randomUUID(), key: who.key, name: who.name, kind, url: url || null, note, at, solidBy: {} } };
}

/* The people's count in plain words: voters and one number per answer. */
function people(poll) {
  if (!poll) return null;
  const c = Tally.count(poll);
  const out = { voters: c.voters };
  for (const row of c.choices || []) out[row.label.toLowerCase()] = row.votes;
  return out;
}

const evidenceView = (e, who) => ({
  id: e.id, name: e.name, kind: e.kind, kindLabel: KINDS[e.kind], url: e.url, note: e.note, at: e.at,
  solidCount: Object.keys(e.solidBy).length, solidByMe: Boolean(who && e.solidBy[who.key]),
});
const stampView = (s) => ({
  id: s.id, verdict: s.verdict, stampedBy: s.stampedBy, at: s.at, keyEvidence: s.keyEvidence, note: s.note,
  peopleAtStamp: s.peopleAtStamp, reopenedAt: s.reopenedAt || null, reopenedBy: s.reopenedBy || null, reopenedWith: s.reopenedWith || null,
});

function card(dataDir, c) {
  const poll = Tally.housePoll(dataDir, c.pollId);
  const stamp = current(c);
  return {
    id: c.id, text: c.text, asker: c.asker, createdAt: c.createdAt,
    status: stamp ? 'settled' : 'gathering', stamp: stamp ? stampView(stamp) : null,
    evidenceCount: c.evidence.length, everStamped: c.stamps.length > 0, people: people(poll), fromPlaza: Boolean(c.plazaPostId),
  };
}

/* One claim in full. Evidence is newest-first and never re-ordered by
   marks; the stamp and the people's count are both here. */
function full(dataDir, c, who) {
  const poll = Tally.housePoll(dataDir, c.pollId);
  const open = c.evidence.length > 0;
  return {
    ...card(dataDir, c), context: c.context, plazaPostId: c.plazaPostId || null,
    evidence: [...c.evidence].reverse().map((e) => evidenceView(e, who)),
    history: [...c.stamps].reverse().map(stampView),
    voteUnlocked: open,
    voteNote: open ? 'One identity, one vote. The count is a count.' : 'Voting opens once someone brings evidence.',
    pollId: c.pollId, myVote: poll && who && poll.votes[who.key] ? poll.votes[who.key].answer : null,
    choices: poll ? poll.choices.filter((x) => x.approved).map((x) => ({ choiceId: x.id, label: x.label })) : [],
    comments: poll ? poll.comments.map((m) => ({ id: m.id, name: m.name, body: m.body, at: m.at })) : [],
    centreNote: 'Proof checks claims about the world. Claims about members, and anything that is really a moderation case, belong to the Centre.',
  };
}

function createHandlers(ctx) {
  const json = ctx.json;
  const now = () => Date.now();
  const body = async (req, res) => {
    try { return JSON.parse(await ctx.readBody(req) || '{}'); } catch { json(res, 400, { ok: false, error: 'That request could not be read.' }); return null; }
  };
  /* Asking, bringing evidence, marking and voting need a saved name. */
  const needMember = (req, res) => {
    const who = ctx.identify(req);
    if (!who) { json(res, 401, { ok: false, error: 'Save a troll name and a password to take part. Until then you can read.' }); return null; }
    if (who.kind === 'mask') { json(res, 403, { ok: false, error: 'A mask can read, but not ask, bring evidence, or vote. Save your name with a password at the Troll Gate to take part.' }); return null; }
    return who;
  };
  const find = (db, id) => db.claims.find((c) => c.id === id);
  const notFound = (res) => json(res, 404, { ok: false, error: 'No such claim stands here.' });
  /* Tally's own vote road asks this before it lets a claim's poll be voted. */
  const proofGate = (claimId) => { const c = find(load(ctx.dataDir), claimId); return Boolean(c && c.evidence.length > 0); };

  function home(req, res) {
    const who = ctx.identify(req);
    const db = load(ctx.dataDir);
    const lastMove = (c) => (c.evidence.length ? Math.max(c.createdAt, c.evidence[c.evidence.length - 1].at) : c.createdAt);
    const show = (list) => list.slice(0, 50).map((c) => card(ctx.dataDir, c));
    const newest = [...db.claims].sort((a, b) => b.createdAt - a.createdAt);
    const gathering = db.claims.filter((c) => !current(c)).sort((a, b) => lastMove(b) - lastMove(a));
    const settled = db.claims.filter((c) => current(c)).sort((a, b) => current(b).at - current(a).at);
    return json(res, 200, {
      ok: true, sentence: SENTENCE, order: 'Newest first. Never ranked by heat, votes, or talk.',
      canTakePart: Boolean(who && who.kind !== 'mask'), canStamp: Boolean(who && who.kind === 'keeper'),
      kinds: Object.entries(KINDS).map(([kind, label]) => ({ kind, label })), verdicts: VERDICTS,
      newest: show(newest), gatheringNow: show(gathering), recentlySettled: show(settled),
      mine: who ? show(newest.filter((c) => c.askerKey === who.key)) : [],
    });
  }

  function read(req, res, id) {
    const who = ctx.identify(req);
    const c = find(load(ctx.dataDir), id);
    if (!c) return notFound(res);
    return json(res, 200, { ok: true, claim: full(ctx.dataDir, c, who), canStamp: Boolean(who && who.kind === 'keeper') });
  }

  /* ASK. With plazaPostId this is "Check this": the post must stand on the Plaza. */
  async function ask(req, res) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    let text = String(data.text || '').trim();
    let context = String(data.context || '').trim();
    const post = String(data.plaza_post_id || '').trim();
    if (post) {
      if (!ctx.placedPostExists('plaza', post)) return json(res, 400, { ok: false, error: 'That Plaza post does not stand.' });
      const found = ctx.placedPostText ? ctx.placedPostText('plaza', post) : '';
      if (!context && found) context = found.slice(0, 1500);
      if (!text && found) text = 'Is it true that: ' + found.slice(0, 240).trim();
    }
    if (!text || text.length > MAX_CLAIM) return json(res, 400, { ok: false, error: `The claim must be between 1 and ${MAX_CLAIM} characters.` });
    if (context.length > MAX_CONTEXT) return json(res, 400, { ok: false, error: `The pasted text must be at most ${MAX_CONTEXT} characters.` });
    const db = load(ctx.dataDir);
    if (db.claims.length >= MAX_CLAIMS) return json(res, 503, { ok: false, error: 'Proof is full for now. Try again later.' });
    const id = crypto.randomUUID(), at = now();
    const made = Tally.houseAsk(ctx.dataDir, id, text.slice(0, 400), at);
    if (made.error) return json(res, 400, { ok: false, error: made.error });
    const claim = { id, askerKey: who.key, asker: who.name, text, context, plazaPostId: post || null, createdAt: at, pollId: made.poll.id, evidence: [], stamps: [] };
    db.claims.push(claim); save(ctx.dataDir, db);
    return json(res, 201, { ok: true, claim: full(ctx.dataDir, claim, who) });
  }

  async function addEvidence(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = load(ctx.dataDir); const c = find(db, id);
    if (!c) return notFound(res);
    if (c.evidence.length >= MAX_EVIDENCE) return json(res, 400, { ok: false, error: 'This claim holds all the evidence it can. Start a new claim for a new question.' });
    const made = buildEvidence(who, data, now());
    if (made.error) return json(res, 400, { ok: false, error: made.error });
    c.evidence.push(made.evidence); save(ctx.dataDir, db);
    return json(res, 200, { ok: true, claim: full(ctx.dataDir, c, who) });
  }

  async function mark(req, res, id, evId) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = load(ctx.dataDir); const c = find(db, id);
    if (!c) return notFound(res);
    const e = c.evidence.find((x) => x.id === evId);
    if (!e) return json(res, 400, { ok: false, error: 'No such evidence.' });
    if (e.key === who.key) return json(res, 400, { ok: false, error: 'You cannot mark your own evidence solid.' });
    if (data.solid === true) e.solidBy[who.key] = true; else delete e.solidBy[who.key];
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, claim: full(ctx.dataDir, c, who) });
  }

  /* VOTE: the word becomes the Tally choice and Tally's applyVote writes it. */
  async function vote(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const c = find(load(ctx.dataDir), id);
    if (!c) return notFound(res);
    if (!proofGate(id)) return json(res, 400, { ok: false, error: 'Voting opens once someone brings evidence.' });
    const bad = Tally.houseVote(ctx.dataDir, c.pollId, who, data.vote, now());
    if (bad) return json(res, 400, { ok: false, error: bad });
    return json(res, 200, { ok: true, claim: full(ctx.dataDir, c, who) });
  }

  /* STAMP: keepers only; no source, no stamp. */
  async function stamp(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    if (who.kind !== 'keeper') return json(res, 403, { ok: false, error: 'Only a knight or dame of the Round Table can stamp a verdict.' });
    const data = await body(req, res); if (!data) return true;
    const db = load(ctx.dataDir); const c = find(db, id);
    if (!c) return notFound(res);
    const verdict = String(data.verdict || '').trim().toUpperCase();
    if (!VERDICTS.includes(verdict)) return json(res, 400, { ok: false, error: 'The verdict is TRUE, FALSE, MIXED, UNPROVEN, or OUTDATED.' });
    const note = String(data.note || '').trim();
    if (note.length > MAX_STAMP_NOTE) return json(res, 400, { ok: false, error: `The stamp note must be at most ${MAX_STAMP_NOTE} characters.` });
    if (current(c)) return json(res, 409, { ok: false, error: 'This claim already wears a stamp. Reopen it with new evidence first.' });
    if (!c.evidence.length) return json(res, 400, { ok: false, error: 'No source, no stamp. Bring evidence first.' });
    const keys = [...new Set(Array.isArray(data.key_evidence) ? data.key_evidence.map(String) : [])];
    if (!keys.length) return json(res, 400, { ok: false, error: 'No source, no stamp. Link the key evidence under the stamp.' });
    if (keys.length > MAX_KEYS) return json(res, 400, { ok: false, error: `Link at most ${MAX_KEYS} key pieces of evidence.` });
    if (keys.some((k) => !c.evidence.some((e) => e.id === k))) return json(res, 400, { ok: false, error: 'Key evidence must be evidence on this claim.' });
    c.stamps.push({ id: crypto.randomUUID(), verdict, stampedBy: who.name, at: now(), keyEvidence: keys, note, peopleAtStamp: people(Tally.housePoll(ctx.dataDir, c.pollId)), reopenedAt: null, reopenedBy: null, reopenedWith: null });
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, claim: full(ctx.dataDir, c, who), plazaCardPosted: false });
  }

  /* REOPEN: any saved troll, with new evidence in the same act. */
  async function reopen(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = load(ctx.dataDir); const c = find(db, id);
    if (!c) return notFound(res);
    if (!current(c)) return json(res, 400, { ok: false, error: 'This claim is not settled, so there is nothing to reopen.' });
    const made = buildEvidence(who, data.evidence, now());
    if (made.error) return json(res, 400, { ok: false, error: made.error });
    c.evidence.push(made.evidence);
    const s = c.stamps[c.stamps.length - 1];
    s.reopenedAt = made.evidence.at; s.reopenedBy = who.name; s.reopenedWith = made.evidence.id;
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, claim: full(ctx.dataDir, c, who) });
  }

  /* The Book of Proof: every claim that ever wore a stamp, searchable. */
  function book(req, res, url) {
    const q = String(url.searchParams.get('q') || '').trim().toLowerCase();
    const db = load(ctx.dataDir);
    const claims = db.claims.filter((c) => c.stamps.length)
      .filter((c) => !q || c.text.toLowerCase().includes(q) || c.context.toLowerCase().includes(q) || c.stamps.some((s) => s.verdict.toLowerCase() === q) || c.evidence.some((e) => e.note.toLowerCase().includes(q)))
      .sort((a, b) => b.stamps[b.stamps.length - 1].at - a.stamps[a.stamps.length - 1].at)
      .map((c) => ({ ...card(ctx.dataDir, c), history: [...c.stamps].reverse().map(stampView) }));
    return json(res, 200, { ok: true, title: 'The Book of Proof', sentence: 'Every settled claim, kept forever, with every stamp it ever wore.', claims });
  }

  function checkedToday(req, res) {
    const since = now() - DAY;
    const claims = load(ctx.dataDir).claims.filter((c) => current(c) && current(c).at >= since).sort((a, b) => current(b).at - current(a).at).map((c) => card(ctx.dataDir, c));
    return json(res, 200, { ok: true, title: 'Checked today', claims });
  }

  function byPost(req, res, postId) {
    const claims = load(ctx.dataDir).claims.filter((c) => c.plazaPostId === postId).sort((a, b) => b.createdAt - a.createdAt).map((c) => card(ctx.dataDir, c));
    return json(res, 200, { ok: true, claims });
  }

  /* A name's Wall shelf: verdict cards for the settled claims they brought evidence to. */
  function wall(req, res, name) {
    const claims = load(ctx.dataDir).claims.filter((c) => current(c) && c.evidence.some((e) => e.name === name)).sort((a, b) => current(b).at - current(a).at)
      .map((c) => ({ ...card(ctx.dataDir, c), theirEvidence: c.evidence.filter((e) => e.name === name).map((e) => ({ id: e.id, kindLabel: KINDS[e.kind], key: current(c).keyEvidence.includes(e.id) })) }));
    return json(res, 200, { ok: true, name, verdictCards: claims });
  }

  async function route(req, res, url) {
    const p = url.pathname;
    if (!p.startsWith('/api/v1/proof/')) return false;
    const m = req.method;
    if (p === '/api/v1/proof/home' && m === 'GET') return home(req, res) || true;
    if (p === '/api/v1/proof/claims' && m === 'POST') return await ask(req, res) || true;
    if (p === '/api/v1/proof/book' && m === 'GET') return book(req, res, url) || true;
    if (p === '/api/v1/proof/checked-today' && m === 'GET') return checkedToday(req, res) || true;
    let g;
    if ((g = /^\/api\/v1\/proof\/by-post\/([^/]+)$/.exec(p)) && m === 'GET') return byPost(req, res, decodeURIComponent(g[1])) || true;
    if ((g = /^\/api\/v1\/proof\/wall\/([^/]+)$/.exec(p)) && m === 'GET') return wall(req, res, decodeURIComponent(g[1])) || true;
    if ((g = /^\/api\/v1\/proof\/claims\/([0-9a-f-]{36})$/.exec(p)) && m === 'GET') return read(req, res, g[1]) || true;
    if ((g = /^\/api\/v1\/proof\/claims\/([0-9a-f-]{36})\/(evidence|vote|stamp|reopen)$/.exec(p)) && m === 'POST') {
      const fn = { evidence: addEvidence, vote, stamp, reopen }[g[2]];
      return await fn(req, res, g[1]) || true;
    }
    if ((g = /^\/api\/v1\/proof\/claims\/([0-9a-f-]{36})\/evidence\/([0-9a-f-]{36})\/solid$/.exec(p)) && m === 'POST') return await mark(req, res, g[1], g[2]) || true;
    return json(res, 404, { ok: false, error: 'No such road in Proof.' }) || true;
  }

  return { route, home, proofGate };
}

module.exports = { createHandlers, buildEvidence, people, current, SENTENCE, KINDS, VERDICTS };
