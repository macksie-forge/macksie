'use strict';
/* PROOF — the website's fact-checking face. The house rules are testable:
   no source, no stamp; the vote is a Tally poll (one identity, one vote) and
   stays shut until evidence exists; only a keeper stamps; reopening keeps
   every stamp; lists are time order; a mask reads but does not take part. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');
const Tally = require('../tally.js');
const Proof = require('../proof.js');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-tally-word';
let portSeq = 48900; // was 46700, shared with opendoors.test.js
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


const ev = (kind) => ({ kind: kind || 'document', url: 'https://example.org/record', note: 'The record itself.' });
const vote = (id, word, h) => call(HOLD.base, 'POST', `/api/v1/proof/claims/${id}/vote`, { vote: word }, h);
const HOLD = { base: '' };

/* ---------- units ---------- */
test('units: evidence is labelled, and carries a link or words', () => {
  const who = { key: 'troll:1', name: 'A' };
  assert.ok(Proof.buildEvidence(who, { kind: 'rumor', url: 'https://a.b' }, 1).error);
  assert.ok(Proof.buildEvidence(who, { kind: 'photo' }, 1).error);
  assert.ok(Proof.buildEvidence(who, { kind: 'photo', url: 'javascript:alert(1)' }, 1).error);
  for (const kind of Object.keys(Proof.KINDS)) assert.ok(Proof.buildEvidence(who, { kind, url: 'https://a.b/x' }, 1).evidence);
  assert.deepEqual(Object.values(Proof.KINDS), ['Original source', 'News report', 'Document', 'Photo', "Someone's post"]);
  assert.deepEqual(Proof.VERDICTS, ['TRUE', 'FALSE', 'MIXED', 'UNPROVEN', 'OUTDATED']);
});
test('units: a mask reads but never asks; a visitor is told to save a name', async () => {
  const sent = [];
  const h = Proof.createHandlers({ dataDir: os.tmpdir(), json: (res, code, obj) => sent.push([code, obj]), readBody: async () => '{}', identify: (req) => req.who, placedPostExists: () => false });
  await h.route({ method: 'POST', url: '/', who: { kind: 'mask', key: 'mask:1', name: 'moth' } }, {}, new URL('http://x/api/v1/proof/claims'));
  assert.equal(sent[0][0], 403);
  await h.route({ method: 'POST', url: '/', who: null }, {}, new URL('http://x/api/v1/proof/claims'));
  assert.equal(sent[1][0], 401);
});
test('units: Check this carries a Plaza post that stands, and only one that stands', async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-proof-unit-'));
  try {
    const sent = [];
    const h = Proof.createHandlers({ dataDir: dir, json: (res, code, obj) => sent.push([code, obj]), readBody: async () => JSON.stringify({ plaza_post_id: 'p1' }), identify: () => ({ kind: 'troll', key: 'troll:1', name: 'Ann' }), placedPostExists: (s, id) => s === 'plaza' && id === 'p1', placedPostText: () => 'BREAKING: the moon is a hologram' });
    await h.route({ method: 'POST', url: '/' }, {}, new URL('http://x/api/v1/proof/claims'));
    assert.equal(sent[0][0], 201, JSON.stringify(sent[0]));
    assert.match(sent[0][1].claim.text, /the moon is a hologram/);
    assert.match(sent[0][1].claim.context, /BREAKING/);
    assert.equal(sent[0][1].claim.fromPlaza, true);
    const h2 = Proof.createHandlers({ dataDir: dir, json: (res, code, obj) => sent.push([code, obj]), readBody: async () => JSON.stringify({ plaza_post_id: 'nope' }), identify: () => ({ kind: 'troll', key: 'troll:1', name: 'Ann' }), placedPostExists: () => false });
    await h2.route({ method: 'POST', url: '/' }, {}, new URL('http://x/api/v1/proof/claims'));
    assert.equal(sent[1][0], 400);
  } finally { fs.rmSync(dir, { recursive: true, force: true }); }
});

/* ---------- over HTTP ---------- */
test('http: the claim loop, vote gate, no source no stamp, keeper-only stamp, reopen keeps history', async () => {
  await withServer(async (base) => {
    HOLD.base = base;
    const ann = await savedTroll(base, 'Annabel');
    const bob = await savedTroll(base, 'Bobbin');
    const kc = await keeper(base);
    assert.equal((await call(base, 'GET', '/api/v1/proof/home')).body.sentence, 'People bring claims here. Together we find the proof and stamp the answer.');
    assert.equal((await call(base, 'POST', '/api/v1/proof/claims', { text: 'x' })).status, 401, 'a visitor reads, never asks');

    const made = await call(base, 'POST', '/api/v1/proof/claims', { text: 'Is it true that cats always land on their feet?' }, ann);
    assert.equal(made.status, 201, JSON.stringify(made.body));
    const c = made.body.claim, id = c.id;
    assert.equal(c.status, 'gathering');
    assert.deepEqual(c.choices.map((x) => x.label), ['True', 'False', 'Mixed', 'Unproven']);
    assert.equal(c.voteUnlocked, false);

    // The vote is shut until evidence exists — on Proof's road AND Tally's own.
    assert.equal((await vote(id, 'false', bob)).status, 400);
    const tallyVote = { answer: { type: 'choices', value: [c.choices[0].choiceId] } };
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${c.pollId}/vote`, tallyVote, bob)).status, 400, "Tally's road is gated too");
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${c.pollId}/close`, {}, ann)).status, 404, "no member closes the house's poll");
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${c.pollId}/suggest`, { label: 'Maybe' }, bob)).status, 400);
    assert.equal((await call(base, 'POST', '/api/v1/tally/polls', { question: 'x?', kind: 'pick_one', choices: [{ label: 'A' }, { label: 'B' }], attach: { surface: 'proof', target_id: id } }, bob)).status, 400, 'members cannot mint a claim poll');

    // NO SOURCE, NO STAMP.
    const none = await call(base, 'POST', `/api/v1/proof/claims/${id}/stamp`, { verdict: 'FALSE', key_evidence: [] }, kc);
    assert.equal(none.status, 400);
    assert.match(none.body.error, /No source, no stamp/);

    // Evidence: labelled, newest first, solid marks count and never reorder.
    assert.equal((await call(base, 'POST', `/api/v1/proof/claims/${id}/evidence`, { kind: 'rumor', url: 'https://a.b' }, bob)).status, 400);
    const one = await call(base, 'POST', `/api/v1/proof/claims/${id}/evidence`, ev('document'), bob);
    assert.equal(one.status, 200, JSON.stringify(one.body));
    const first = one.body.claim.evidence[0].id;
    const two = await call(base, 'POST', `/api/v1/proof/claims/${id}/evidence`, ev('photo'), ann);
    assert.equal(two.body.claim.evidence[0].kindLabel, 'Photo');
    assert.equal(two.body.claim.evidence[1].id, first);
    assert.equal((await call(base, 'POST', `/api/v1/proof/claims/${id}/evidence/${first}/solid`, { solid: true }, bob)).status, 400, 'not your own');
    const marked = await call(base, 'POST', `/api/v1/proof/claims/${id}/evidence/${first}/solid`, { solid: true }, ann);
    assert.equal(marked.body.claim.evidence[1].solidCount, 1);
    assert.equal(marked.body.claim.evidence[1].id, first, 'a mark never moves a piece');

    // VOTE: one identity, one vote — the count lives in Tally's poll.
    assert.equal((await vote(id, 'false', bob)).status, 200);
    const again = await vote(id, 'mixed', bob);
    assert.equal(again.body.claim.people.voters, 1);
    assert.equal(again.body.claim.people.false, 0);
    assert.equal(again.body.claim.people.mixed, 1);
    const tallySide = await call(base, 'GET', '/api/v1/tally/polls/' + c.pollId, null, ann);
    assert.equal(tallySide.body.poll.counts.voters, 1);
    assert.equal((await vote(id, 'maybe', bob)).status, 400);

    // STAMP: not for a saved troll; keepers only.
    assert.equal((await call(base, 'POST', `/api/v1/proof/claims/${id}/stamp`, { verdict: 'FALSE', key_evidence: [first] }, ann)).status, 403);
    assert.equal((await call(base, 'POST', `/api/v1/proof/claims/${id}/stamp`, { verdict: 'FALSE', key_evidence: ['nope'] }, kc)).status, 400);
    const stamped = await call(base, 'POST', `/api/v1/proof/claims/${id}/stamp`, { verdict: 'mixed', key_evidence: [first], note: 'Mostly.' }, kc);
    assert.equal(stamped.status, 200, JSON.stringify(stamped.body));
    assert.equal(stamped.body.claim.status, 'settled');
    assert.equal(stamped.body.claim.stamp.verdict, 'MIXED');
    assert.equal(stamped.body.claim.stamp.peopleAtStamp.mixed, 1, "the people's count is printed beside the stamp");
    assert.equal(stamped.body.claim.people.voters, 1, 'the live count stays too');
    assert.equal((await call(base, 'POST', `/api/v1/proof/claims/${id}/stamp`, { verdict: 'TRUE', key_evidence: [first] }, kc)).status, 409);

    // The Book, Checked today, and the Wall.
    assert.equal((await call(base, 'GET', '/api/v1/proof/book?q=cats')).body.claims[0].id, id);
    assert.equal((await call(base, 'GET', '/api/v1/proof/book?q=zebra')).body.claims.length, 0);
    assert.equal((await call(base, 'GET', '/api/v1/proof/checked-today')).body.claims[0].id, id);
    const wall = await call(base, 'GET', '/api/v1/proof/wall/Bobbin');
    assert.equal(wall.body.verdictCards[0].stamp.verdict, 'MIXED');
    assert.equal(wall.body.verdictCards[0].theirEvidence[0].key, true);
    assert.equal((await call(base, 'GET', '/api/v1/proof/wall/Nobody')).body.verdictCards.length, 0);

    // REOPEN needs new evidence; no stamp is ever erased.
    assert.equal((await call(base, 'POST', `/api/v1/proof/claims/${id}/reopen`, { evidence: { kind: 'photo' } }, bob)).status, 400);
    const reopened = await call(base, 'POST', `/api/v1/proof/claims/${id}/reopen`, { evidence: ev('original_source') }, bob);
    assert.equal(reopened.status, 200, JSON.stringify(reopened.body));
    assert.equal(reopened.body.claim.status, 'gathering');
    assert.equal(reopened.body.claim.history[0].verdict, 'MIXED');
    assert.ok(reopened.body.claim.history[0].reopenedAt);
    const newest = reopened.body.claim.evidence[0].id;
    const second = await call(base, 'POST', `/api/v1/proof/claims/${id}/stamp`, { verdict: 'OUTDATED', key_evidence: [newest] }, kc);
    assert.equal(second.body.claim.history.length, 2);

    // Home, in time order; the claim's talk rides Tally's comment road.
    const home = await call(base, 'GET', '/api/v1/proof/home', null, ann);
    assert.equal(home.body.recentlySettled[0].id, id);
    assert.equal(home.body.gatheringNow.length, 0);
    assert.equal(home.body.canStamp, false);
    assert.equal((await call(base, 'GET', '/api/v1/proof/home', null, kc)).body.canStamp, true);
    assert.equal((await call(base, 'POST', `/api/v1/tally/polls/${c.pollId}/comments`, { body: 'Physics says otherwise.' }, bob)).status, 200);
    assert.equal((await call(base, 'GET', '/api/v1/proof/claims/' + id)).body.claim.comments.length, 1);
  });
});
test('page: the plain sentence, the purple law, the language switch, no engagement words', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'proof.html'), 'utf8');
  assert.ok(html.includes('People bring claims here. Together we find the proof and stamp the answer.'));
  assert.ok(html.includes('/lang.js') && html.includes('MACKSIE_PAGE_I18N'));
  assert.ok(html.includes('#5E2B97'));
  assert.ok(!/teal|#0{2}[89a-f]{1}[0-9a-f]{3}\b/i.test(html), 'zero teal');
  assert.ok(!/#9A7B24|brass|gold/i.test(html), 'brass only on butterfly artwork, this page has none');
  assert.ok(html.includes('prefers-reduced-motion:reduce'));
  assert.ok(html.includes('Never ranked by heat, votes, or talk.') || /Never ranked by heat/.test(fs.readFileSync(path.join(__dirname, '..', 'proof.js'), 'utf8')));
  assert.ok(!/trending|popular|sponsored|boost/i.test(html.replace(/never ranked/gi, '')));
  const hexes = new Set(html.match(/#[0-9a-fA-F]{6}\b/g).map((c) => c.toUpperCase()));
  for (const h of hexes) assert.ok(['#1B0B33', '#5E2B97', '#B38AE6', '#F3ECFB', '#EDE4F7', '#FFFFFF', '#0A0A10', '#3B1A66', '#6B5A85', '#D9C9EE', '#4B3A66', '#BBA6D8'].includes(h), h + ' is in the purple/black/white family');
  const server = fs.readFileSync(path.join(__dirname, '..', 'server.js'), 'utf8');
  assert.ok(server.includes("'/proof.html'") && server.includes("'/proof': '/proof.html'"));
  assert.ok(!/\.sort\(/.test(html.slice(html.indexOf('function claimPage'), html.indexOf('function askForm'))), 'the claim page sorts nothing');
});
test('porch: Proof is an app on the Plaza, not a grid tile; the grid is sixteen tiles, the Centre and Melee stand', () => {
  // The 33-space grid is retired (founder's lapis order, 2026-12-21):
  // the home grid is sixteen app tiles around the Round Table.
  // Proof is not one of the tiles; it stands in the home footer
  // and on the Plaza, as before.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  assert.ok(!html.includes('<title>Proof:'), 'Proof is not a tile on the lapis grid');
  assert.ok(html.includes('href="/proof"'), 'Proof stands in the home footer');
  assert.ok(html.includes('sixteen apps in four wings'), 'the grid is sixteen apps around the Round Table');
  assert.ok(html.includes('href="/melee.html"'), 'Melee stands as a tile');
  assert.ok(fs.readFileSync(path.join(__dirname, '..', 'public', 'plaza.html'), 'utf8').includes('href="/proof"'), 'the Plaza links to Proof');
  assert.equal(crypto.createHash('sha256').update(fs.readFileSync(path.join(__dirname, '..', 'public', 'melee.html'))).digest('hex').startsWith('e19fd811'), true, 'melee byte-lock');
});
