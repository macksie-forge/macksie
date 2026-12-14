'use strict';
/* TALLY — the polling app, website face (app #34, founder order 2026-12-13).

   "Ask a question, let people vote, watch the count together."

   A tally is a count, and the old tally sticks were split so both sides
   held proof of it. Same spirit here: ask, vote, and the count is honest.

   THE FAIRNESS LAW (canon): counts are counts. No weighting, no
   boosting, no sponsored poll, no ranking by engagement. Every list is
   ordered by time alone — newest first, or soonest-closing first.

   ONE MEMBER, ONE VOTE: votes live in an object keyed by the voter's
   stable identity (a saved troll's id, or a keeper's seat), so a second
   vote REPLACES the first and can never add to it. The identity comes
   from the request's keys (trolls.identify) — never from a body. Masks
   (mayfly, free to mint) read but do not vote or ask; a saved troll —
   a name and a password — votes like any account. Roundtable status is
   never self-assigned: only a keeper (knight or dame, by their own
   hashed key) may post the Daily Question.

   The website keeps its own polls in data/tally.json. The Rust Core
   keeps the members' polls behind the door; the two stores are separate
   until a bridge is built (the lane report says so). */

const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');

const SENTENCE = 'Ask a question, let people vote, watch the count together.';
const HOUR = 3600e3, DAY = 86400e3;
const CLOSES = { hour: HOUR, day: DAY, week: 7 * DAY, never: null };
const KINDS = ['pick_one', 'pick_many', 'ranked', 'rate', 'scale'];
const MIN_CHOICES = 2, MAX_CHOICES = 6, MAX_Q = 500, MAX_LABEL = 120, MAX_PENDING = 12, MAX_COMMENT = 2000, MAX_COMMENTS = 500;
const MAX_POLLS = 5000;

function file(dir) { return path.join(dir, 'tally.json'); }
function load(dir) {
  try { const d = JSON.parse(fs.readFileSync(file(dir), 'utf8')); if (Array.isArray(d.polls)) return d; } catch { /* a first run */ }
  return { polls: [] };
}
function save(dir, db) {
  const tmp = file(dir) + '.tmp';
  fs.writeFileSync(tmp, JSON.stringify(db, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, file(dir));
}

/* Close every poll whose deadline has passed, stamped at the deadline
   itself so the FINAL time is the printed one. */
function sweep(db, now) {
  let changed = false;
  for (const p of db.polls) {
    if (!p.closedAt && p.closesAt && p.closesAt <= now) { p.closedAt = p.closesAt; changed = true; }
  }
  return changed;
}

const text = (v, max, what) => {
  const t = String(v == null ? '' : v).trim();
  if (!t || t.length > max) return { error: `${what} must be between 1 and ${max} characters.` };
  return { t };
};
/* A choice's photo may only be a path on this house — never another
   site, so no visitor's address leaks to a stranger's server. */
const okPhoto = (v) => typeof v === 'string' && /^\/[A-Za-z0-9_\-./?=&%]{1,200}$/.test(v) && !v.startsWith('//') && !v.includes('..');

function newChoice(label, photo, suggestedBy, approved) {
  const l = text(label, MAX_LABEL, 'A choice');
  if (l.error) return l;
  if (photo && !okPhoto(photo)) return { error: 'A choice picture must be a picture kept on this house.' };
  return { choice: { id: crypto.randomUUID(), label: l.t, photo: photo || null, suggestedBy: suggestedBy || null, approved } };
}

/* Build a poll from a request body. Returns {poll} or {error}. */
function buildPoll(body, asker, now, opts = {}) {
  const q = text(body.question, MAX_Q, 'The question');
  if (q.error) return q;
  const yesNo = body.yes_no === true || body.kind === 'yes_no';
  const kind = yesNo ? 'pick_one' : String(body.kind || 'pick_one');
  if (!KINDS.includes(kind)) return { error: 'Kind: pick_one, pick_many, ranked, rate, scale, or yes_no.' };
  const word = opts.closesIn !== undefined ? opts.closesIn : (body.closes_in || 'day');
  if (!(word in CLOSES)) return { error: 'Closes in: hour, day, week, or never.' };
  let choices = [];
  if (yesNo) {
    choices = ['Yes', 'No'].map((l) => newChoice(l, null, null, true).choice);
  } else if (kind === 'rate' || kind === 'scale') {
    if (Array.isArray(body.choices) && body.choices.length) return { error: 'A rating or a scale has no choices — just the question.' };
  } else {
    const raw = Array.isArray(body.choices) ? body.choices : [];
    if (raw.length < MIN_CHOICES || raw.length > MAX_CHOICES) return { error: `Give between ${MIN_CHOICES} and ${MAX_CHOICES} choices.` };
    for (const c of raw) {
      const made = newChoice(c && c.label, c && c.photo, null, true);
      if (made.error) return made;
      choices.push(made.choice);
    }
    if (new Set(choices.map((c) => c.label.toLowerCase())).size !== choices.length) return { error: 'Two choices say the same thing.' };
  }
  const poll = {
    id: crypto.randomUUID(), askerKey: asker.key, asker: asker.name, askerKind: asker.kind,
    question: q.t, kind, yesNo, choices, createdAt: now,
    closesAt: CLOSES[word] == null ? null : now + CLOSES[word], closedAt: null,
    allowChange: body.allow_change !== false, named: body.named === true, hideUntilVoted: body.hide_until_voted === true,
    attach: null, dailyDay: opts.dailyDay == null ? null : opts.dailyDay, pinned: false, votes: {}, comments: [],
  };
  return { poll };
}

/* Does an answer fit the poll? Returns an error string, or '' when fine. */
function badAnswer(poll, a) {
  const ids = poll.choices.filter((c) => c.approved).map((c) => c.id);
  const uniq = (arr) => new Set(arr).size === arr.length;
  if (!a || typeof a !== 'object') return 'That answer could not be read.';
  if (poll.kind === 'pick_one') {
    if (a.type !== 'choices' || !Array.isArray(a.value) || a.value.length !== 1 || !ids.includes(a.value[0])) return 'Pick exactly one of the choices.';
  } else if (poll.kind === 'pick_many') {
    if (a.type !== 'choices' || !Array.isArray(a.value) || !a.value.length || !uniq(a.value) || a.value.some((x) => !ids.includes(x))) return 'Pick one or more of the choices, each once.';
  } else if (poll.kind === 'ranked') {
    if (a.type !== 'ranking' || !Array.isArray(a.value) || !a.value.length || !uniq(a.value) || a.value.some((x) => !ids.includes(x))) return 'Rank the choices in order, each once.';
  } else if (poll.kind === 'rate') {
    if (a.type !== 'rating' || !Number.isInteger(a.value) || a.value < 1 || a.value > 5) return 'Rate from 1 to 5.';
  } else if (poll.kind === 'scale') {
    if (a.type !== 'scale' || !Number.isInteger(a.value) || a.value < 0 || a.value > 100) return 'Slide between 0 and 100.';
  }
  return '';
}

/* Cast or change one vote on a poll: the ONE place a vote is written.
   The key is the voter's stable identity, so a second vote replaces the
   first and never adds. Returns an error string, or '' when it stood.
   Proof's claim polls vote through here too — no second voting system. */
function applyVote(p, who, answer, at) {
  if (p.closedAt) return 'This poll is closed. Its count is final.';
  const bad = badAnswer(p, answer);
  if (bad) return bad;
  const had = Boolean(p.votes[who.key]);
  if (had && !p.allowChange) return 'You already voted, and the asker has locked votes.';
  p.votes[who.key] = { name: who.name, answer, at, changed: had };
  return '';
}

/* The honest count — plain numbers, no weighting. */
function count(poll) {
  const votes = Object.values(poll.votes);
  const voters = votes.length;
  const approved = poll.choices.filter((c) => c.approved);
  if (poll.kind === 'pick_one' || poll.kind === 'pick_many') {
    return { voters, choices: approved.map((c) => ({ choiceId: c.id, label: c.label, votes: votes.filter((v) => v.answer.value.includes(c.id)).length })) };
  }
  if (poll.kind === 'ranked') {
    // Borda: first place is worth n, last 1, unranked 0.
    const n = approved.length;
    return { voters, choices: approved.map((c) => {
      let points = 0, firstPlaces = 0;
      for (const v of votes) { const i = v.answer.value.indexOf(c.id); if (i >= 0) { points += n - i; if (i === 0) firstPlaces += 1; } }
      return { choiceId: c.id, label: c.label, firstPlaces, points };
    }) };
  }
  const nums = votes.map((v) => v.answer.value);
  const avg = voters ? nums.reduce((a, b) => a + b, 0) / voters : 0;
  if (poll.kind === 'rate') {
    const stars = [0, 0, 0, 0, 0]; nums.forEach((n) => { stars[n - 1] += 1; });
    return { voters, stars, average: Math.round(avg * 100) / 100 };
  }
  const bands = new Array(10).fill(0); nums.forEach((n) => { bands[Math.min(9, Math.floor(n / 10))] += 1; });
  return { voters, bands, average: Math.round(avg * 10) / 10 };
}

/* One poll as the caller may see it. Votes themselves are never sent:
   only counts, the caller's own answer, and (named polls, once results
   are visible) who voted what. A quiet poll never names a voter. */
function view(poll, who) {
  const mine = who ? poll.votes[who.key] : null;
  const final = Boolean(poll.closedAt);
  const resultsVisible = !poll.hideUntilVoted || final || Boolean(mine) || Boolean(who && who.key === poll.askerKey);
  const pub = (c) => ({ choiceId: c.id, label: c.label, photo: c.photo, suggestedBy: c.suggestedBy });
  return {
    id: poll.id, asker: poll.asker, question: poll.question, kind: poll.kind, yesNo: poll.yesNo,
    choices: poll.choices.filter((c) => c.approved).map(pub),
    waitingSuggestions: poll.choices.filter((c) => !c.approved && who && (who.key === poll.askerKey || c.suggestedByKey === who.key)).map(pub),
    createdAt: poll.createdAt, closesAt: poll.closesAt, closedAt: poll.closedAt, final,
    allowChange: poll.allowChange, named: poll.named, hideUntilVoted: poll.hideUntilVoted,
    attach: poll.attach, daily: poll.dailyDay != null, pinned: poll.pinned,
    myVote: mine ? mine.answer : null, resultsVisible,
    counts: resultsVisible ? count(poll) : null,
    voters: poll.named && resultsVisible ? Object.values(poll.votes).map((v) => ({ name: v.name, answer: v.answer })) : null,
    comments: poll.comments.map((c) => ({ id: c.id, name: c.name, body: c.body, at: c.at })),
  };
}

const newestFirst = (polls) => [...polls].sort((a, b) => b.createdAt - a.createdAt);

function createHandlers(ctx) {
  const json = ctx.json;
  const now = () => Date.now();
  const open = () => { const db = load(ctx.dataDir); if (sweep(db, now())) save(ctx.dataDir, db); return db; };
  const body = async (req, res) => {
    try { return JSON.parse(await ctx.readBody(req) || '{}'); } catch { json(res, 400, { ok: false, error: 'That request could not be read.' }); return null; }
  };
  /* Asking, voting and suggesting need a saved name; the plain words say so. */
  const needMember = (req, res) => {
    const who = ctx.identify(req);
    if (!who) { json(res, 401, { ok: false, error: 'Save a troll name and a password to take part. Until then you can read.' }); return null; }
    if (who.kind === 'mask') { json(res, 403, { ok: false, error: 'A mask can read, but not vote or ask. Save your name with a password at the Troll Gate to take part.' }); return null; }
    return who;
  };
  const find = (db, id) => db.polls.find((p) => p.id === id);

  function home(req, res) {
    const who = ctx.identify(req);
    const db = open();
    const all = newestFirst(db.polls);
    const mine = who ? all.filter((p) => p.askerKey === who.key) : [];
    const voted = who ? all.filter((p) => p.votes[who.key]) : [];
    const closing = all.filter((p) => !p.closedAt && p.closesAt).sort((a, b) => a.closesAt - b.closesAt);
    const todayDay = Math.floor(now() / DAY);
    const daily = db.polls.find((p) => p.dailyDay === todayDay);
    const v = (list) => list.slice(0, 50).map((p) => view(p, who));
    return json(res, 200, {
      ok: true, sentence: SENTENCE, canTakePart: Boolean(who && who.kind !== 'mask'), canPostDaily: Boolean(who && who.kind === 'keeper'),
      daily: daily ? view(daily, who) : null, closingSoon: v(closing), mine: v(mine), voted: v(voted), newest: v(all),
    });
  }

  function read(req, res, id) {
    const who = ctx.identify(req);
    const p = find(open(), id);
    if (!p) return json(res, 404, { ok: false, error: 'No such poll.' });
    return json(res, 200, { ok: true, poll: view(p, who), isAsker: Boolean(who && who.key === p.askerKey) });
  }

  async function create(req, res, daily) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    if (daily && who.kind !== 'keeper') return json(res, 403, { ok: false, error: 'Only a knight or dame of the Round Table can post the Daily Question.' });
    const t = now();
    const built = buildPoll(data, who, t, daily ? { dailyDay: Math.floor(t / DAY), closesIn: 'never' } : {});
    if (built.error) return json(res, 400, { ok: false, error: built.error });
    const poll = built.poll;
    if (daily) poll.closesAt = (Math.floor(t / DAY) + 1) * DAY; // a house question is for today
    if (!daily && data.attach) {
      const a = data.attach;
      if (!a || !['plaza', 'commons', 'room'].includes(a.surface)) return json(res, 400, { ok: false, error: 'Attach to a plaza post or a commons topic.' });
      if (a.surface === 'room') return json(res, 400, { ok: false, error: 'Rooms live in the app. Make a room poll there.' });
      if (!ctx.placedPostExists(a.surface, String(a.target_id || ''))) return json(res, 400, { ok: false, error: 'That post is not standing on the ' + (a.surface === 'plaza' ? 'Plaza' : 'Commons') + '.' });
      poll.attach = { surface: a.surface, targetId: String(a.target_id) };
    }
    const db = open();
    if (db.polls.length >= MAX_POLLS) return json(res, 503, { ok: false, error: 'Tally is full for now. Try again later.' });
    if (daily && db.polls.some((p) => p.dailyDay === poll.dailyDay)) return json(res, 409, { ok: false, error: "Today's Daily Question is already posted." });
    db.polls.push(poll); save(ctx.dataDir, db);
    return json(res, 201, { ok: true, poll: view(poll, who) });
  }

  async function vote(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = open(); const p = find(db, id);
    if (!p) return json(res, 404, { ok: false, error: 'No such poll.' });
    // A claim's poll (Proof) stays shut until the claim has evidence.
    if (p.attach && p.attach.surface === 'proof' && ctx.proofGate && !ctx.proofGate(p.attach.targetId)) return json(res, 400, { ok: false, error: 'Voting opens once someone brings evidence.' });
    const bad = applyVote(p, who, data.answer, now());
    if (bad) return json(res, 400, { ok: false, error: bad });
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, poll: view(p, who) });
  }

  async function suggest(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = open(); const p = find(db, id);
    if (!p) return json(res, 404, { ok: false, error: 'No such poll.' });
    if (p.closedAt) return json(res, 400, { ok: false, error: 'This poll is closed.' });
    if (p.yesNo || !['pick_one', 'pick_many', 'ranked'].includes(p.kind) || (p.attach && p.attach.surface === 'proof')) return json(res, 400, { ok: false, error: 'This poll takes no extra choices.' });
    const made = newChoice(data.label, data.photo, who.name, false);
    if (made.error) return json(res, 400, { ok: false, error: made.error });
    if (p.choices.some((c) => c.label.toLowerCase() === made.choice.label.toLowerCase())) return json(res, 400, { ok: false, error: 'That choice is already there.' });
    if (p.choices.filter((c) => !c.approved).length >= MAX_PENDING) return json(res, 400, { ok: false, error: 'Too many suggestions are waiting on the asker.' });
    made.choice.suggestedByKey = who.key;
    p.choices.push(made.choice); save(ctx.dataDir, db);
    return json(res, 200, { ok: true, poll: view(p, who) });
  }

  async function decide(req, res, id, choiceId) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = open(); const p = find(db, id);
    if (!p || p.askerKey !== who.key) return json(res, 404, { ok: false, error: 'No such poll.' });
    if (p.closedAt) return json(res, 400, { ok: false, error: 'This poll is closed.' });
    const i = p.choices.findIndex((c) => c.id === choiceId && !c.approved);
    if (i < 0) return json(res, 400, { ok: false, error: 'No such suggestion.' });
    if (data.approve === true) {
      if (p.choices.filter((c) => c.approved).length >= MAX_CHOICES) return json(res, 400, { ok: false, error: `A poll holds at most ${MAX_CHOICES} choices.` });
      p.choices[i].approved = true;
    } else p.choices.splice(i, 1);
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, poll: view(p, who) });
  }

  function close(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const db = open(); const p = find(db, id);
    if (!p || p.askerKey !== who.key) return json(res, 404, { ok: false, error: 'No such poll.' });
    if (!p.closedAt) p.closedAt = now();
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, poll: view(p, who) });
  }

  async function pin(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = open(); const p = find(db, id);
    if (!p || p.askerKey !== who.key) return json(res, 404, { ok: false, error: 'No such poll.' });
    if (!p.closedAt) return json(res, 400, { ok: false, error: 'Only a closed poll, with its FINAL count, can be pinned.' });
    p.pinned = data.pinned === true; save(ctx.dataDir, db);
    return json(res, 200, { ok: true, poll: view(p, who) });
  }

  async function comment(req, res, id) {
    const who = needMember(req, res); if (!who) return true;
    const data = await body(req, res); if (!data) return true;
    const db = open(); const p = find(db, id);
    if (!p) return json(res, 404, { ok: false, error: 'No such poll.' });
    const t = text(data.body, MAX_COMMENT, 'A comment');
    if (t.error) return json(res, 400, { ok: false, error: t.error });
    if (p.comments.length >= MAX_COMMENTS) return json(res, 400, { ok: false, error: 'This talk is full.' });
    p.comments.push({ id: crypto.randomUUID(), name: who.name, key: who.key, body: t.t, at: now() });
    save(ctx.dataDir, db);
    return json(res, 200, { ok: true, poll: view(p, who) });
  }

  /* A member's Wall shelf: pinned FINAL polls, and named votes. Quiet
     polls never appear. */
  function wall(req, res, name) {
    const who = ctx.identify(req);
    const db = open();
    const all = newestFirst(db.polls);
    const pinned = all.filter((p) => p.pinned && p.asker === name).map((p) => view(p, who));
    const namedVotes = all.filter((p) => p.named).flatMap((p) => Object.values(p.votes).filter((v) => v.name === name).map((v) => ({ pollId: p.id, question: p.question, answer: v.answer, at: v.at })));
    return json(res, 200, { ok: true, name, pinned, namedVotes });
  }

  /* Route table: returns true when it answered. */
  async function route(req, res, url) {
    const p = url.pathname;
    if (!p.startsWith('/api/v1/tally/')) return false;
    const m = req.method;
    if (p === '/api/v1/tally/home' && m === 'GET') return home(req, res) || true;
    if (p === '/api/v1/tally/polls' && m === 'POST') return await create(req, res, false) || true;
    if (p === '/api/v1/tally/daily' && m === 'POST') return await create(req, res, true) || true;
    let g;
    if ((g = /^\/api\/v1\/tally\/wall\/([^/]+)$/.exec(p)) && m === 'GET') return wall(req, res, decodeURIComponent(g[1])) || true;
    if ((g = /^\/api\/v1\/tally\/polls\/([0-9a-f-]{36})$/.exec(p)) && m === 'GET') return read(req, res, g[1]) || true;
    if ((g = /^\/api\/v1\/tally\/polls\/([0-9a-f-]{36})\/(vote|suggest|close|pin|comments)$/.exec(p)) && m === 'POST') {
      const fn = { vote, suggest, close, pin, comments: comment }[g[2]];
      return await fn(req, res, g[1]) || true;
    }
    if ((g = /^\/api\/v1\/tally\/polls\/([0-9a-f-]{36})\/suggestions\/([0-9a-f-]{36})$/.exec(p)) && m === 'POST') return await decide(req, res, g[1], g[2]) || true;
    return json(res, 404, { ok: false, error: 'No such road in Tally.' }) || true;
  }

  return { route, home };
}

/* ---- the house door, for Proof (proof.js) ----
   A claim's vote is a poll in THIS store, asked by the house, so no
   member can close, pin, or reshape it. These three are the only ways
   Proof touches polls; every vote still goes through applyVote. */
const HOUSE = { key: 'house:proof', name: 'Proof', kind: 'house' };
const PROOF_WORDS = ['True', 'False', 'Mixed', 'Unproven'];

function houseAsk(dataDir, claimId, question, at) {
  const built = buildPoll({ question, kind: 'pick_one', choices: PROOF_WORDS.map((label) => ({ label })) }, HOUSE, at, { closesIn: 'never' });
  if (built.error) return built;
  built.poll.attach = { surface: 'proof', targetId: claimId };
  const db = load(dataDir);
  if (db.polls.length >= MAX_POLLS) return { error: 'Tally is full for now. Try again later.' };
  db.polls.push(built.poll); save(dataDir, db);
  return { poll: built.poll };
}
function housePoll(dataDir, pollId) { return load(dataDir).polls.find((p) => p.id === pollId) || null; }
function houseVote(dataDir, pollId, who, word, at) {
  const db = load(dataDir);
  const p = db.polls.find((x) => x.id === pollId);
  if (!p) return 'No such poll.';
  const choice = p.choices.find((c) => c.approved && c.label.toLowerCase() === String(word || '').trim().toLowerCase());
  if (!choice) return 'Vote True, False, Mixed, or Unproven.';
  const bad = applyVote(p, who, { type: 'choices', value: [choice.id] }, at);
  if (bad) return bad;
  save(dataDir, db);
  return '';
}

module.exports = { createHandlers, buildPoll, badAnswer, applyVote, count, view, sweep, houseAsk, housePoll, houseVote, HOUSE, PROOF_WORDS, SENTENCE };
