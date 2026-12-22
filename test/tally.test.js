'use strict';
/* TALLY — the website's polling face. The fairness law is testable:
   one identity, one vote (a second vote replaces, never adds); counts
   are counts (no ranking by engagement); quiet polls never name a
   voter; results can be hidden until voted; FINAL on close; the Daily
   Question is for a keeper only; a mask reads but does not vote. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');
const Tally = require('../tally.js');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-tally-word';
let portSeq = 46300;
async function withServer(fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-tally-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test', MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY) };
  delete env.SMTP_HOST;
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}
async function call(base, method, p, body, headers) {
  const r = await fetch(base + p, { method, headers: { 'Content-Type': 'application/json', ...(headers || {}) }, body: method === 'GET' ? undefined : JSON.stringify(body || {}) });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
let ipSeq = 0;
async function savedTroll(base, name) {
  const r = await call(base, 'POST', '/api/v1/trolls/signup', { name, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': `10.7.0.${++ipSeq}` });
  assert.ok(r.status === 200 || r.status === 201, `save ${name}: ${r.status} ${JSON.stringify(r.body)}`);
  const resp = await fetch(base + '/api/v1/trolls/login', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-Forwarded-For': `10.7.1.${++ipSeq}` }, body: JSON.stringify({ name, password: 'under-the-bridge-9' }) });
  const cookie = (resp.headers.getSetCookie ? resp.headers.getSetCookie() : []).find((c) => c.startsWith('macksie_troll='));
  const token = cookie ? decodeURIComponent(cookie.split(';')[0].split('=')[1]) : (await resp.json()).token;
  assert.ok(token, 'a session for ' + name);
  return { Authorization: `Bearer ${token}` };
}
async function keeper(base) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key: KNIGHT_KEY }) });
  const cookie = (r.headers.getSetCookie ? r.headers.getSetCookie() : []).find((c) => c.startsWith('macksie_keeper='));
  assert.ok(cookie, 'keeper cookie');
  return { Cookie: cookie.split(';')[0] };
}

/* ---------- units ---------- */
const who = (key, name, kind) => ({ key, name, kind: kind || 'troll' });
test('units: one identity, one vote, a second vote replaces, never adds', () => {
  const built = Tally.buildPoll({ question: 'Colour?', choices: [{ label: 'Red' }, { label: 'Blue' }, { label: 'Green' }] }, who('a', 'A'), 1000);
  const poll = built.poll;
  const [r, b] = poll.choices.map((c) => c.id);
  assert.equal(Tally.badAnswer(poll, { type: 'choices', value: [r] }), '');
  poll.votes.a = { name: 'A', answer: { type: 'choices', value: [r] } };
  poll.votes.a = { name: 'A', answer: { type: 'choices', value: [b] } };
  const c = Tally.count(poll);
  assert.equal(c.voters, 1);
  assert.deepEqual(c.choices.map((x) => x.votes), [0, 1, 0]);
  assert.ok(Tally.badAnswer(poll, { type: 'choices', value: [r, b] }), 'pick-one takes one');
  assert.ok(Tally.badAnswer(poll, { type: 'rating', value: 3 }), 'the answer must fit the kind');
});
test('units: every kind builds and counts plainly; bounds hold', () => {
  const yn = Tally.buildPoll({ question: 'Ok?', yes_no: true }, who('a', 'A'), 1);
  assert.deepEqual(yn.poll.choices.map((c) => c.label), ['Yes', 'No']);
  assert.ok(Tally.buildPoll({ question: 'x', choices: [{ label: 'one' }] }, who('a', 'A'), 1).error, 'two choices at least');
  assert.ok(Tally.buildPoll({ question: 'x', choices: Array.from({ length: 7 }, (_, i) => ({ label: 'c' + i })) }, who('a', 'A'), 1).error, 'six at most');
  assert.ok(Tally.buildPoll({ question: 'x', choices: [{ label: 'a', photo: 'https://elsewhere.example/p.png' }, { label: 'b' }] }, who('a', 'A'), 1).error, 'a picture stays on this house');
  const rate = Tally.buildPoll({ question: 'Stars?', kind: 'rate' }, who('a', 'A'), 1).poll;
  rate.votes = { a: { answer: { type: 'rating', value: 5 } }, b: { answer: { type: 'rating', value: 2 } } };
  assert.equal(Tally.count(rate).average, 3.5);
  const ranked = Tally.buildPoll({ question: 'Rank?', kind: 'ranked', choices: [{ label: 'A' }, { label: 'B' }, { label: 'C' }] }, who('a', 'A'), 1).poll;
  const [A, B, C] = ranked.choices.map((c) => c.id);
  ranked.votes = { x: { answer: { type: 'ranking', value: [A, B, C] } }, y: { answer: { type: 'ranking', value: [B, A] } } };
  const rc = Tally.count(ranked).choices;
  assert.equal(rc[0].points, 3 + 2);
  assert.equal(rc[1].firstPlaces, 1);
});
test('units: a deadline passing closes the poll at the printed time', () => {
  const poll = Tally.buildPoll({ question: 'Soon?', yes_no: true, closes_in: 'hour' }, who('a', 'A'), 0).poll;
  const db = { polls: [poll] };
  assert.equal(Tally.sweep(db, poll.closesAt - 1), false);
  assert.equal(Tally.sweep(db, poll.closesAt + 5), true);
  assert.equal(poll.closedAt, poll.closesAt);
});
test('units: a mask reads but never votes or asks; a visitor is told to save a name', async () => {
  const sent = [];
  const h = Tally.createHandlers({ dataDir: os.tmpdir(), json: (res, code, obj) => sent.push([code, obj]), readBody: async () => '{}', identify: (req) => req.who, placedPostExists: () => false });
  await h.route({ method: 'POST', url: '/', who: { kind: 'mask', key: 'mask:1', name: 'moth' } }, {}, new URL('http://x/api/v1/tally/polls'));
  assert.equal(sent[0][0], 403);
  await h.route({ method: 'POST', url: '/', who: null }, {}, new URL('http://x/api/v1/tally/polls'));
  assert.equal(sent[1][0], 401);
});

/* ---------- over HTTP ---------- */
test('http: vote, change, quiet, hidden-until-voted, FINAL, suggestions', async () => {
  await withServer(async (base) => {
    const ann = await savedTroll(base, 'Annabel');
    const bob = await savedTroll(base, 'Bobbin');
    const made = await call(base, 'POST', '/api/v1/tally/polls', { question: 'Which colour?', kind: 'pick_one', closes_in: 'day', hide_until_voted: true, choices: [{ label: 'Red' }, { label: 'Blue' }, { label: 'Green' }] }, ann);
    assert.equal(made.status, 201, JSON.stringify(made.body));
    const id = made.body.poll.id;
    assert.ok(made.body.poll.closesAt, 'the deadline is printed');
    const ids = made.body.poll.choices.map((c) => c.choiceId);
    // a visitor reads, but sees no count while it is hidden; and cannot vote
    const visitor = await call(base, 'GET', '/api/v1/tally/polls/' + id);
    assert.equal(visitor.body.poll.resultsVisible, false);
    assert.equal(visitor.body.poll.counts, null);
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${id}/vote`, { answer: { type: 'choices', value: [ids[0]] } })).status, 401);
    // Bob is hidden from the count until he votes; then one vote, changed, still one
    assert.equal((await call(base, 'GET', '/api/v1/tally/polls/' + id, null, bob)).body.poll.counts, null);
    const v1 = await call(base, 'POST', `/api/v1/tally/polls/${id}/vote`, { answer: { type: 'choices', value: [ids[0]] } }, bob);
    assert.equal(v1.status, 200, JSON.stringify(v1.body));
    const v2 = await call(base, 'POST', `/api/v1/tally/polls/${id}/vote`, { voter: 'someone else', answer: { type: 'choices', value: [ids[1]] } }, bob);
    assert.equal(v2.body.poll.counts.voters, 1, 'one member, one vote');
    assert.deepEqual(v2.body.poll.counts.choices.map((c) => c.votes), [0, 1, 0]);
    assert.equal(v2.body.poll.voters, null, 'a quiet poll never names a voter');
    assert.ok(!JSON.stringify(v2.body).includes('Bobbin'), 'the quiet answer never carries the voter\'s name');
    // a suggestion waits for the asker
    const sug = await call(base, 'POST', `/api/v1/tally/polls/${id}/suggest`, { label: 'Pink' }, bob);
    assert.equal(sug.body.poll.choices.length, 3);
    const waiting = sug.body.poll.waitingSuggestions[0].choiceId;
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${id}/suggestions/${waiting}`, { approve: true }, bob)).status, 404, 'only the asker decides');
    const ok = await call(base, 'POST', `/api/v1/tally/polls/${id}/suggestions/${waiting}`, { approve: true }, ann);
    assert.equal(ok.body.poll.choices.length, 4);
    // only the asker closes; the close is FINAL and refuses more votes
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${id}/close`, {}, bob)).status, 404);
    const closed = await call(base, 'POST', `/api/v1/tally/polls/${id}/close`, {}, ann);
    assert.equal(closed.body.poll.final, true);
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${id}/vote`, { answer: { type: 'choices', value: [ids[0]] } }, bob)).status, 400);
    assert.equal(((await call(base, 'POST', `/api/v1/tally/polls/${id}/pin`, { pinned: true }, ann)).body.poll || {}).pinned, true);
    const wall = await call(base, 'GET', '/api/v1/tally/wall/Annabel');
    assert.equal(wall.body.pinned.length, 1);
    assert.equal(wall.body.namedVotes.length, 0);
    // the home page orders by time alone and names no ranking
    const home = await call(base, 'GET', '/api/v1/tally/home', null, ann);
    assert.equal(home.body.sentence, 'Ask a question, let people vote, watch the count together.');
    assert.equal(home.body.mine.length, 1);
  });
});
test('http: named polls show who voted; the Daily Question is for a keeper, once a day', async () => {
  await withServer(async (base) => {
    const ann = await savedTroll(base, 'Annabel');
    const named = await call(base, 'POST', '/api/v1/tally/polls', { question: 'Pizza?', yes_no: true, named: true, allow_change: false }, ann);
    const id = named.body.poll.id;
    const yes = named.body.poll.choices[0].choiceId;
    const voted = await call(base, 'POST', `/api/v1/tally/polls/${id}/vote`, { answer: { type: 'choices', value: [yes] } }, ann);
    assert.deepEqual(voted.body.poll.voters.map((v) => v.name), ['Annabel']);
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${id}/vote`, { answer: { type: 'choices', value: [yes] } }, ann)).status, 400, 'locked votes');
    assert.equal((await call(base, 'GET', '/api/v1/tally/wall/Annabel')).body.namedVotes[0].question, 'Pizza?');
    // a saved troll cannot post the Daily Question, however they ask
    const body = { question: 'Tea or coffee?', choices: [{ label: 'Tea' }, { label: 'Coffee' }] };
    assert.equal((await call(base, 'POST', '/api/v1/tally/daily', body, ann)).status, 403);
    const kc = await keeper(base);
    const posted = await call(base, 'POST', '/api/v1/tally/daily', body, kc);
    assert.equal(posted.status, 201, JSON.stringify(posted.body));
    assert.equal(posted.body.poll.daily, true);
    assert.equal((await call(base, 'POST', '/api/v1/tally/daily', body, kc)).status, 409);
    assert.equal((await call(base, 'GET', '/api/v1/tally/home')).body.daily.question, 'Tea or coffee?');
  });
});
test('page: the plain sentence, the purple law, the language switch, and no engagement words', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'tally.html'), 'utf8');
  assert.ok(html.includes('Ask a question, let people vote, watch the count together.'));
  assert.ok(html.includes('/lang.js') && html.includes('MACKSIE_PAGE_I18N'));
  assert.ok(html.includes('#5E2B97'));
  assert.ok(!/teal|#0{2}[89a-f]{1}[0-9a-f]{3}\b/i.test(html), 'zero teal');
  assert.ok(!/#9A7B24|brass|gold/i.test(html), 'brass only on butterfly artwork, this page has none');
  assert.ok(html.includes('prefers-reduced-motion:reduce'));
  assert.ok(html.includes('Never ranked by votes or comments.'));
  assert.ok(!/trending|popular|sponsored|boost/i.test(html.replace(/no ranking|never ranked/gi, '')));
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  assert.ok(server.includes("'/tally.html'") && server.includes("'/tally': '/tally.html'"));
});
test('porch: the grid is sixteen tiles; Tally is an app on the Plaza, not a grid tile', () => {
  // The 33-space grid is retired (founder's lapis order, 2026-12-21):
  // the home grid is sixteen app tiles around the Round Table.
  // Tally is not one of the tiles; it stands in the home footer
  // and on the Plaza, as before.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  assert.ok(!html.includes('<title>Tally:'), 'Tally is not a tile on the lapis grid');
  assert.ok(html.includes('href="/tally"'), 'Tally stands in the home footer');
  assert.ok(html.includes('sixteen apps in four wings'), 'the grid is sixteen apps around the Round Table');
  assert.ok(fs.readFileSync(path.join(__dirname, '..', 'public', 'plaza.html'), 'utf8').includes('href="/tally"'), 'the Plaza links to Tally');
  assert.equal(crypto.createHash('sha256').update(fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'))).digest('hex').startsWith('e19fd811'), true, 'melee byte-lock');
});
