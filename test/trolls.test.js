'use strict';
/* The Troll Gate: signup + double opt-in, posting, media, marks,
   reputation math, the Plaza/Commons pipeline, the founders' queue,
   reports/holds, and applications ("Why do you knock?"). */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const T = require('../trolls.js');
const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-test-word';
const DAME_KEY = 'dame-test-word';

let portSeq = 48180; // was 44180, shared with forge.test.js
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-trolls-'));
  const port = ++portSeq;
  const env = { ...process.env, PORT: String(port), HOST: '127.0.0.1', MACKSIE_DATA_DIR: dir, PUBLIC_BASE_URL: `http://127.0.0.1:${port}`, NODE_ENV: 'test' };
  delete env.SMTP_HOST;
  Object.assign(env, extraEnv || {});
  const child = spawn(process.execPath, [path.join(__dirname, '..', 'server.js')], { env, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  try {
    for (let i = 0; i < 50; i++) { try { const r = await fetch(base + '/api/v1/health'); if (r.ok) break; } catch {} await new Promise((r) => setTimeout(r, 100)); }
    await fn(base, dir);
  } finally { child.kill(); fs.rmSync(dir, { recursive: true, force: true }); }
}
const KEEPER_ENV = { MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY), MACKSIE_KEEPER_DAME_SHA256: sha256(DAME_KEY) };

async function jpost(base, p, body, headers) {
  const r = await fetch(base + p, { method: 'POST', headers: { 'Content-Type': 'application/json', ...(headers || {}) }, body: JSON.stringify(body || {}) });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function jget(base, p, headers) {
  const r = await fetch(base + p, { headers: headers || {} });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
let ipSeq = 0;
async function makeTroll(base, email, name) {
  const ip = `10.9.0.${++ipSeq}`; // the gate rate-limits per IP; each troll knocks from its own
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': ip });
  assert.equal(r.status, 201, `signup ${name}: ${JSON.stringify(r.body)}`);
  assert.ok(r.body.devConfirmUrl, 'dev confirm link present without SMTP');
  const conf = await fetch(r.body.devConfirmUrl);
  assert.equal(conf.status, 200);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  assert.ok(cookie, 'confirm sets the troll cookie');
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, auth: { Authorization: `Bearer ${token}` } };
}
async function keeperCookie(base, key) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }) });
  assert.equal(r.status, 200, `keeper auth: ${r.status}`);
  const cookies = r.headers.getSetCookie ? r.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_keeper='));
  assert.ok(cookie, 'keeper cookie set');
  await r.json();
  return { Cookie: cookie.split(';')[0] };
}

/* ---------- units ---------- */
test('units: name rules, media sniffing, reputation math', () => {
  assert.ok(T.validTrollName('Grub').name);
  assert.ok(T.validTrollName('x').error, 'too short');
  assert.ok(T.validTrollName('Knight').error, 'reserved');
  assert.ok(T.validTrollName('bad💀name').error, 'charset');
  assert.equal(T.sniffMedia(Buffer.from('ID3xxxx')), 'audio/mpeg');
  assert.equal(T.sniffMedia(Buffer.from('OggSxxxx')), 'audio/ogg');
  assert.equal(T.sniffMedia(Buffer.from([0x1a, 0x45, 0xdf, 0xa3, 0])), 'video/webm');
  assert.equal(T.sniffMedia(Buffer.from('xxxxftypisom')), 'mp4-family');
  assert.equal(T.sniffMedia(Buffer.from('plain text here')), null);
  const store = { trolls: [], media: [], applications: [], keeperSessions: [], posts: [
    { id: 'a', trollId: 't1', status: 'visible', marks: [{}, {}], placements: { plaza: { by: 'knight' }, commons: null } },
    { id: 'b', trollId: 't1', status: 'held', marks: [{}], placements: { plaza: null, commons: { by: 'dame' } } },
    { id: 'c', trollId: 't1', status: 'rejected', marks: [{}, {}, {}], placements: { plaza: { by: 'knight' }, commons: { by: 'dame' } } },
    { id: 'd', trollId: 't2', status: 'visible', marks: [{}], placements: { plaza: null, commons: null } },
  ] };
  // visible only: 2 marks + 3 for the plaza placement; held and rejected count nothing
  assert.equal(T.reputationFor(store, 't1'), 5);
  assert.equal(T.reputationFor(store, 't2'), 1);
  assert.equal(T.PROMOTION_THRESHOLD, 33);
  assert.ok(T.isPromoted(33) && !T.isPromoted(32));
});

/* ---------- signup ---------- */
test('troll signup: validation, persistence, double opt-in, credential', async () => {
  await withServer({}, async (base, dir) => {
    let n = 0;
    const su = (body) => jpost(base, '/api/v1/trolls/signup', body, { 'X-Forwarded-For': `10.8.0.${++n}` }); // the gate counts knocks per IP
    let r = await su({ email: 'junk', name: 'Grub', consent: true });
    assert.equal(r.status, 422, 'bad email');
    r = await su({ email: 'a@example.com', name: 'Grub', consent: false });
    assert.equal(r.status, 422, 'no consent');
    r = await su({ email: 'a@example.com', name: 'Knight', consent: true });
    assert.equal(r.status, 422, 'reserved name');
    r = await su({ email: 'a@example.com', name: 'Grub', consent: true, password: 'under-the-bridge-9' });
    assert.equal(r.status, 201);
    const first = r;
    const store = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    assert.equal(store.trolls.length, 1);
    assert.equal(store.trolls[0].status, 'pending');
    assert.ok(!store.trolls[0].credTokenHash, 'no credential before confirmation');
    assert.ok(!JSON.stringify(store).includes(first.body.devConfirmUrl.split('token=')[1]), 'raw confirm token never stored');
    // the Scroll list is a different store and stays untouched
    assert.ok(!fs.existsSync(path.join(dir, 'subscribers.json')), 'troll emails never enter the Scroll list');
    r = await su({ email: 'b@example.com', name: 'grub', consent: true, password: 'under-the-bridge-9' });
    assert.equal(r.status, 409, 'name taken, case-insensitive');
    // bad confirm token gets the written refusal
    const bad = await fetch(base + '/trolls/confirm?token=nope');
    assert.ok((await bad.text()).includes('THE WORD IS NOT KNOWN'));
    // the real confirm works and posting opens
    const grub = await makeTroll(base, 'c@example.com', 'GrubTwo');
    const posted = await jpost(base, '/api/v1/trolls/posts', { text: 'first words under the bridge' }, grub.auth);
    assert.equal(posted.status, 201);
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts.length, 1);
    assert.equal(board.body.posts[0].name, 'GrubTwo');
    // the first troll confirms, then its email cannot sign up again
    const conf = await fetch(first.body.devConfirmUrl); await conf.text();
    r = await su({ email: 'a@example.com', name: 'Other', consent: true, password: 'under-the-bridge-9' });
    assert.equal(r.status, 409, 'confirmed email already holds an account');
  });
});

test('posting: auth required, caps, frozen name', async () => {
  await withServer({}, async (base) => {
    let r = await jpost(base, '/api/v1/trolls/posts', { text: 'anon words' });
    assert.equal(r.status, 401, 'no key, no post');
    const t = await makeTroll(base, 'p@example.com', 'Poster');
    r = await jpost(base, '/api/v1/trolls/posts', { text: 'x'.repeat(501) }, t.auth);
    assert.equal(r.status, 422, 'over the cap');
    r = await jpost(base, '/api/v1/trolls/posts', { text: '   ' }, t.auth);
    assert.equal(r.status, 422, 'empty and no offering');
    r = await jpost(base, '/api/v1/trolls/posts', { text: 'exactly five hundred ' + 'x'.repeat(478) }, t.auth);
    assert.equal(r.status, 201);
    assert.equal(r.body.post.name, 'Poster');
  });
});

/* ---------- media ---------- */
test('media: mime + magic agreement, caps, serving rules', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const t = await makeTroll(base, 'm@example.com', 'Minstrel');
    const up = (buf, type, headers) => fetch(base + '/api/v1/trolls/media', { method: 'POST', headers: { 'Content-Type': type, ...(headers || t.auth) }, body: buf });
    let r = await up(Buffer.from('hello'), 'text/plain');
    assert.equal(r.status, 415, 'undeclared kind refused');
    r = await up(Buffer.from([0x89, 0x50, 0x4e, 0x47, 1, 2, 3]), 'audio/mpeg');
    assert.equal(r.status, 415, 'png wearing mp3 clothes refused');
    const mp3 = Buffer.concat([Buffer.from('ID3'), Buffer.alloc(2048, 7)]);
    r = await up(mp3, 'audio/mpeg');
    assert.equal(r.status, 201, 'honest mp3 taken');
    const upBody = await r.json();
    // unattached media is served to no one
    let g = await fetch(`${base}/api/v1/trolls/media?id=${upBody.id}`);
    assert.equal(g.status, 404, 'unattached offering is not public');
    // oversize audio refused (valid header, 5 MiB + 1 of body)
    const big = Buffer.concat([Buffer.from('ID3'), Buffer.alloc(T.AUDIO_MAX_BYTES - 2, 1)]);
    assert.equal(big.length, T.AUDIO_MAX_BYTES + 1);
    r = await up(big, 'audio/mpeg');
    assert.equal(r.status, 413, 'audio cap enforced');
    // another troll cannot post my offering
    const other = await makeTroll(base, 'o@example.com', 'Other');
    let p = await jpost(base, '/api/v1/trolls/posts', { text: 'stolen sounds', mediaId: upBody.id }, other.auth);
    assert.equal(p.status, 422);
    p = await jpost(base, '/api/v1/trolls/posts', { text: 'a song', mediaId: upBody.id }, t.auth);
    assert.equal(p.status, 201);
    g = await fetch(`${base}/api/v1/trolls/media?id=${upBody.id}`);
    assert.equal(g.status, 200, 'attached to a visible post: served');
    assert.equal(g.headers.get('content-type'), 'audio/mpeg');
    assert.deepEqual(Buffer.from(await g.arrayBuffer()), mp3);
    // hold the post: the offering goes dark for the public, not for a keeper
    const postId = p.body.post.id;
    const reporters = [];
    for (let i = 0; i < 3; i++) reporters.push(await makeTroll(base, `r${i}@example.com`, `Reporter${i}`));
    for (const rep of reporters) await jpost(base, `/api/v1/trolls/posts/${postId}/report`, { reason: 'spam' }, rep.auth);
    g = await fetch(`${base}/api/v1/trolls/media?id=${upBody.id}`);
    assert.equal(g.status, 404, 'held post media is dark');
    const kc = await keeperCookie(base, KNIGHT_KEY);
    g = await fetch(`${base}/api/v1/trolls/media?id=${upBody.id}`, { headers: kc });
    assert.equal(g.status, 200, 'a keeper may still view what the queue must judge');
  });
});

/* ---------- marks + reports ---------- */
test('marks: one per troll, changeable, never your own; reports hold at three', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'Author');
    const b = await makeTroll(base, 'b@example.com', 'Marker');
    const p = await jpost(base, '/api/v1/trolls/posts', { text: 'mark me' }, a.auth);
    const id = p.body.post.id;
    let r = await jpost(base, `/api/v1/trolls/posts/${id}/marks`, { mark: 'blade' }, a.auth);
    assert.equal(r.status, 403, 'never your own');
    r = await jpost(base, `/api/v1/trolls/posts/${id}/marks`, { mark: 'star' }, b.auth);
    assert.equal(r.status, 422, 'unknown mark');
    r = await jpost(base, `/api/v1/trolls/posts/${id}/marks`, { mark: 'blade' }, b.auth);
    assert.equal(r.status, 200);
    assert.equal(r.body.post.markTotal, 1);
    r = await jpost(base, `/api/v1/trolls/posts/${id}/marks`, { mark: 'skull' }, b.auth);
    assert.equal(r.body.post.markTotal, 1, 'changing a mark replaces it');
    assert.equal(r.body.post.marks.skull, 1);
    let me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 1);
    // reports: dupe refused; the third distinct report holds the post
    r = await jpost(base, `/api/v1/trolls/posts/${id}/report`, { reason: 'bogus' }, b.auth);
    assert.equal(r.status, 422);
    r = await jpost(base, `/api/v1/trolls/posts/${id}/report`, { reason: 'spam' }, b.auth);
    assert.equal(r.body.held, false);
    r = await jpost(base, `/api/v1/trolls/posts/${id}/report`, { reason: 'spam' }, b.auth);
    assert.equal(r.status, 409, 'one report per troll');
    const c = await makeTroll(base, 'c@example.com', 'Third');
    const d = await makeTroll(base, 'd@example.com', 'Fourth');
    await jpost(base, `/api/v1/trolls/posts/${id}/report`, { reason: 'harassment' }, c.auth);
    r = await jpost(base, `/api/v1/trolls/posts/${id}/report`, { reason: 'other' }, d.auth);
    assert.equal(r.body.held, true, 'third report holds');
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts.length, 0, 'held post leaves the board');
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 0, 'a held post lends no standing');
  });
});

/* ---------- the pipeline + the keepers ---------- */
test('keepers: no hashes no queue; wrong word refused; attribution on every act', async () => {
  await withServer({}, async (base) => {
    const r = await jpost(base, '/api/v1/keepers/auth', { key: KNIGHT_KEY });
    assert.equal(r.status, 404, 'with no keeper hashes configured, the queue does not exist');
  });
  await withServer(KEEPER_ENV, async (base, dir) => {
    let r = await jpost(base, '/api/v1/keepers/auth', { key: 'a-guess' });
    assert.equal(r.status, 401, 'wrong word');
    r = await jget(base, '/api/v1/keepers/queue');
    assert.equal(r.status, 401, 'queue needs a keeper');
    const a = await makeTroll(base, 'a@example.com', 'Hopeful');
    const p1 = await jpost(base, '/api/v1/trolls/posts', { text: 'for the plaza' }, a.auth);
    const p2 = await jpost(base, '/api/v1/trolls/posts', { text: 'for the fire' }, a.auth);
    let plaza = await jget(base, '/api/v1/trolls/plaza');
    assert.equal(plaza.body.posts.length, 0, 'nothing stands in the Plaza unapproved');
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q.body.approver, 'knight');
    assert.equal(q.body.posts.length, 2);
    r = await jpost(base, '/api/v1/keepers/decide', { postId: p1.body.post.id, action: 'plaza' }, knight);
    assert.equal(r.status, 200);
    plaza = await jget(base, '/api/v1/trolls/plaza');
    assert.equal(plaza.body.posts.length, 1);
    assert.equal(plaza.body.posts[0].placedBy, 'knight', 'the act carries the actor');
    let me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 3, 'an approval is worth three');
    const dame = await keeperCookie(base, DAME_KEY);
    r = await jpost(base, '/api/v1/keepers/decide', { postId: p1.body.post.id, action: 'commons' }, dame);
    assert.equal(r.status, 200);
    const commons = await jget(base, '/api/v1/trolls/commons');
    assert.equal(commons.body.posts[0].placedBy, 'dame');
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 6, 'two placements, six standing');
    // rejection: gone from every public surface, kept in the record
    r = await jpost(base, '/api/v1/keepers/decide', { postId: p2.body.post.id, action: 'reject' }, dame);
    assert.equal(r.status, 200);
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts.length, 1, 'rejected post leaves the board');
    const store = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    const rec = store.posts.find((p) => p.id === p2.body.post.id);
    assert.equal(rec.status, 'rejected');
    assert.equal(rec.rejectedBy, 'dame', 'rejection is attributed too');
    const q2 = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q2.body.posts.length, 1, 'the queue keeps only what can still be judged');
    // restore: hold p1 by reports, then a keeper restores it
    const reps = [];
    for (let i = 0; i < 3; i++) reps.push(await makeTroll(base, `h${i}@example.com`, `Hunter${i}`));
    for (const rep of reps) await jpost(base, `/api/v1/trolls/posts/${p1.body.post.id}/report`, { reason: 'other' }, rep.auth);
    plaza = await jget(base, '/api/v1/trolls/plaza');
    assert.equal(plaza.body.posts.length, 0, 'a held post leaves the Plaza too');
    r = await jpost(base, '/api/v1/keepers/decide', { postId: p1.body.post.id, action: 'restore' }, knight);
    assert.equal(r.status, 200);
    plaza = await jget(base, '/api/v1/trolls/plaza');
    assert.equal(plaza.body.posts.length, 1, 'restored, placements intact');
  });
});

/* ---------- applications ---------- */
test('applications: the knock at 33, one open knock, decline and re-knock, the grant', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    const a = await makeTroll(base, 'a@example.com', 'Climber');
    let r = await jpost(base, '/api/v1/trolls/apply', { answer: 'let me in' }, a.auth);
    assert.equal(r.status, 403, 'below standing, no knock');
    // earn it: three posts, nine markers mark them all (27), founders place one post twice (+6) = 33
    const posts = [];
    for (let i = 0; i < 3; i++) posts.push((await jpost(base, '/api/v1/trolls/posts', { text: `word ${i}` }, a.auth)).body.post.id);
    for (let i = 0; i < 9; i++) {
      const m = await makeTroll(base, `m${i}@example.com`, `Marker${i}`);
      for (const id of posts) await jpost(base, `/api/v1/trolls/posts/${id}/marks`, { mark: 'candle' }, m.auth);
    }
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const dame = await keeperCookie(base, DAME_KEY);
    await jpost(base, '/api/v1/keepers/decide', { postId: posts[0], action: 'plaza' }, knight);
    await jpost(base, '/api/v1/keepers/decide', { postId: posts[0], action: 'commons' }, dame);
    let me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 33);
    assert.equal(me.body.promoted, true);
    assert.equal(me.body.canApply, true);
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts[0].promoted, true, 'the board shows a troll of standing');
    r = await jpost(base, '/api/v1/trolls/apply', { answer: 'I have swept the bridge for a year. Let me hold a broom inside.' }, a.auth);
    assert.equal(r.status, 201);
    const appId = r.body.application.id;
    r = await jpost(base, '/api/v1/trolls/apply', { answer: 'again' }, a.auth);
    assert.equal(r.status, 409, 'one open knock only');
    // dame declines; the troll keeps trolling and must earn 9 more
    r = await jpost(base, '/api/v1/keepers/decide-application', { applicationId: appId, action: 'decline' }, dame);
    assert.equal(r.status, 200);
    assert.equal(r.body.application.decidedBy, 'dame');
    r = await jpost(base, '/api/v1/trolls/apply', { answer: 'once more' }, a.auth);
    assert.equal(r.status, 403, 'a decline must be out-earned by 9');
    // a new day dawns (the settlement caps a troll at 3 posts a day):
    // age the first three posts past the rolling day, straight in the store
    const storeFile = path.join(dir, 'trolls.json');
    const st = JSON.parse(fs.readFileSync(storeFile, 'utf8'));
    for (const p of st.posts) p.createdAt = new Date(Date.now() - 25 * 3600 * 1000).toISOString();
    fs.writeFileSync(storeFile, JSON.stringify(st));
    const p4 = (await jpost(base, '/api/v1/trolls/posts', { text: 'more work' }, a.auth)).body.post.id;
    // nine fresh trolls mark the new post: +9 standing, the decline is out-earned
    for (let i = 0; i < 9; i++) {
      const m = await makeTroll(base, `n${i}@example.com`, `NewMark${i}`);
      await jpost(base, `/api/v1/trolls/posts/${p4}/marks`, { mark: 'blade' }, m.auth);
    }
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.reputation, 42);
    r = await jpost(base, '/api/v1/trolls/apply', { answer: 'I swept. I marked. I am still here.' }, a.auth);
    assert.equal(r.status, 201, 'out-earned the decline: knock again');
    const app2 = r.body.application.id;
    r = await jpost(base, '/api/v1/keepers/decide-application', { applicationId: app2, action: 'grant' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.application.decidedBy, 'knight');
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.body.granted, true);
    const board2 = await jget(base, '/api/v1/trolls/board');
    assert.ok(board2.body.posts.every((p) => p.granted), 'GRANTED rides beside the name on the board');
    r = await jpost(base, '/api/v1/trolls/apply', { answer: 'thrice' }, a.auth);
    assert.equal(r.status, 409, 'the granted do not knock');
  });
});

/* ---------- troll shops + troll Pulse (PULSE.md §6, item (e)) ---------- */
const SHOP1 = { sign: 'Underbridge Wares', open: true, listings: [
  { id: 'mug', title: 'A clay mug', words: 'Thrown and glazed.', price_cents: 1200, kind: 'thing' },
  { id: 'song', title: 'A song for your feast', words: 'Sung under your window.', price_cents: 0, kind: 'making' },
] };

test('shops: set is keyed, born held, validation refuses whole and writes nothing', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    let r = await jpost(base, '/api/v1/trolls/shop', { shop: SHOP1 });
    assert.equal(r.status, 401, 'keyless shop set refused');
    const t = await makeTroll(base, 'shop@example.com', 'Shopkeep');
    r = await jpost(base, '/api/v1/trolls/shop', { shop: { sign: 'x'.repeat(61), open: true, listings: [] } }, t.auth);
    assert.equal(r.status, 422, 'sign over the cap refused');
    r = await jpost(base, '/api/v1/trolls/shop', { shop: { sign: 'Ok', open: true, listings: [{ id: 'a', title: 'A', words: '', price_cents: -1, kind: 'thing' }] } }, t.auth);
    assert.equal(r.status, 422, 'negative price refused');
    r = await jpost(base, '/api/v1/trolls/shop', { shop: { sign: 'Ok', open: true, listings: [{ id: 'a', title: 'A', words: '', price_cents: 1.5, kind: 'thing' }] } }, t.auth);
    assert.equal(r.status, 422, 'fractional cents refused');
    r = await jpost(base, '/api/v1/trolls/shop', { shop: { sign: 'Ok', open: true, listings: [{ id: 'a', title: 'A', words: '', price_cents: 1, kind: 'deed' }] } }, t.auth);
    assert.equal(r.status, 422, 'unknown kind refused');
    let me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.shop, null, 'a refused set writes nothing');
    r = await jpost(base, '/api/v1/trolls/shop', { shop: SHOP1 }, t.auth);
    assert.equal(r.status, 200);
    assert.equal(r.body.shop.sign, 'Underbridge Wares');
    assert.ok(r.body.shop.listings.every((l) => l.state === 'held'), 'every new listing is born held');
    me = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.equal(me.body.shop.listings.length, 2, '/me carries the shop, states and all');
    // held listings never appear in public
    let shops = await jget(base, '/api/v1/trolls/shops');
    assert.equal(shops.body.shops.length, 1);
    assert.equal(shops.body.shops[0].listings.length, 0, 'held listings are not public');
    // pulse.json discipline: the shop rests in trolls.json, not the pulse store
    assert.ok(!fs.existsSync(path.join(dir, 'pulse.json')), 'no pulse store until an announcement is spoken');
  });
});

test('shops: the keeper court places and refuses; unchanged keeps state, changed is re-held', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const t = await makeTroll(base, 'court@example.com', 'Stallholder');
    await jpost(base, '/api/v1/trolls/shop', { shop: SHOP1 }, t.auth);
    const storeMe = await jget(base, '/api/v1/trolls/me', t.auth);
    assert.ok(storeMe.body.shop);
    // keeper-less decide is refused
    let r = await jpost(base, '/api/v1/keepers/decide-shop', { trollId: 'x', listingId: 'mug', action: 'place' });
    assert.equal(r.status, 401, 'decide-shop needs a keeper');
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q.body.shopListings.length, 2, 'the queue holds every held listing');
    const held = q.body.shopListings.find((s) => s.listing.id === 'mug');
    assert.equal(held.mask, 'Stallholder');
    assert.equal(held.sign, 'Underbridge Wares');
    const trollId = held.trollId;
    r = await jpost(base, '/api/v1/keepers/decide-shop', { trollId, listingId: 'mug', action: 'place' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.listing.state, 'placed');
    assert.equal(r.body.listing.placedBy, 'knight', 'placement is attributed');
    // deciding a placed listing 409s
    r = await jpost(base, '/api/v1/keepers/decide-shop', { trollId, listingId: 'mug', action: 'refuse' }, knight);
    assert.equal(r.status, 409, 'a ruled listing cannot be ruled again');
    // public reads show the placed listing only
    let shops = await jget(base, '/api/v1/trolls/shops');
    assert.deepEqual(shops.body.shops[0].listings.map((l) => l.id), ['mug']);
    assert.ok(!('state' in shops.body.shops[0].listings[0]), 'the public face carries no court state');
    let one = await jget(base, '/api/v1/trolls/shop?mask=Stallholder');
    assert.equal(one.status, 200);
    assert.equal(one.body.shop.listings.length, 1);
    one = await jget(base, '/api/v1/trolls/shop?mask=NoSuchMask');
    assert.equal(one.status, 404, 'unknown mask 404s plainly');
    // refuse the other listing (by dame): it never appears publicly
    const dame = await keeperCookie(base, DAME_KEY);
    r = await jpost(base, '/api/v1/keepers/decide-shop', { trollId, listingId: 'song', action: 'refuse' }, dame);
    assert.equal(r.body.listing.state, 'refused');
    assert.equal(r.body.listing.refusedBy, 'dame');
    shops = await jget(base, '/api/v1/trolls/shops');
    assert.deepEqual(shops.body.shops[0].listings.map((l) => l.id), ['mug'], 'a refused listing never appears');
    // unchanged re-set keeps the placed state; a changed listing is born held again
    r = await jpost(base, '/api/v1/trolls/shop', { shop: SHOP1 }, t.auth);
    const mug = r.body.shop.listings.find((l) => l.id === 'mug');
    assert.equal(mug.state, 'placed', 'an unchanged listing keeps its state');
    assert.equal(mug.placedBy, 'knight');
    const changed = { ...SHOP1, listings: SHOP1.listings.map((l) => l.id === 'mug' ? { ...l, price_cents: 1500 } : l) };
    r = await jpost(base, '/api/v1/trolls/shop', { shop: changed }, t.auth);
    assert.equal(r.body.shop.listings.find((l) => l.id === 'mug').state, 'held', 'a changed listing waits again');
    shops = await jget(base, '/api/v1/trolls/shops');
    assert.equal(shops.body.shops[0].listings.length, 0, 'the re-held listing leaves the public shelf');
    // a refused listing that comes back changed is born held again too
    const songBack = { ...changed, listings: changed.listings.map((l) => l.id === 'song' ? { ...l, words: 'Sung twice.' } : l) };
    r = await jpost(base, '/api/v1/trolls/shop', { shop: songBack }, t.auth);
    assert.equal(r.body.shop.listings.find((l) => l.id === 'song').state, 'held', 'a refused listing returned changed waits again');
    const q2 = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q2.body.shopListings.length, 2, 'both re-held listings stand before the Table');
  });
});

test('pulse: announce is keyed and born held; the court places it onto the public river', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    let r = await jpost(base, '/api/v1/trolls/announce', { title: 'New mugs', words: 'Fresh from the kiln.' });
    assert.equal(r.status, 401, 'keyless announce refused');
    const t = await makeTroll(base, 'pulse@example.com', 'Crier');
    r = await jpost(base, '/api/v1/trolls/announce', { title: 'x'.repeat(81), words: '' }, t.auth);
    assert.equal(r.status, 422, 'title over the cap refused');
    r = await jpost(base, '/api/v1/trolls/announce', { title: 'New mugs', words: 'Fresh from the kiln.', listing_id: 'mug' }, t.auth);
    assert.equal(r.status, 201);
    assert.equal(r.body.announcement.state, 'held', 'an announcement is born held');
    assert.equal(r.body.announcement.mask, 'Crier');
    const annId = r.body.announcement.id;
    // it rests in its own store
    const pulse = JSON.parse(fs.readFileSync(path.join(dir, 'pulse.json'), 'utf8'));
    assert.equal(pulse.announcements.length, 1);
    assert.equal(pulse.announcements[0].state, 'held');
    // held: not on the public river
    let river = await jget(base, '/api/v1/trolls/pulse');
    assert.equal(river.body.announcements.length, 0);
    // keeper-less decide refused; the queue shows the held announcement
    r = await jpost(base, '/api/v1/keepers/decide-pulse', { announcementId: annId, action: 'place' });
    assert.equal(r.status, 401, 'decide-pulse needs a keeper');
    const knight = await keeperCookie(base, KNIGHT_KEY);
    const q = await jget(base, '/api/v1/keepers/queue', knight);
    assert.equal(q.body.pulseAnnouncements.length, 1);
    assert.equal(q.body.pulseAnnouncements[0].id, annId);
    r = await jpost(base, '/api/v1/keepers/decide-pulse', { announcementId: annId, action: 'place' }, knight);
    assert.equal(r.status, 200);
    assert.equal(r.body.announcement.placedBy, 'knight');
    river = await jget(base, '/api/v1/trolls/pulse');
    assert.equal(river.body.announcements.length, 1, 'placed: the announcement flows');
    assert.equal(river.body.announcements[0].title, 'New mugs');
    assert.equal(river.body.announcements[0].listing_id, 'mug');
    // a refused announcement never flows
    r = await jpost(base, '/api/v1/trolls/announce', { title: 'Closing sale', words: 'Everything must go.' }, t.auth);
    const ann2 = r.body.announcement.id;
    const dame = await keeperCookie(base, DAME_KEY);
    r = await jpost(base, '/api/v1/keepers/decide-pulse', { announcementId: ann2, action: 'refuse' }, dame);
    assert.equal(r.body.announcement.state, 'refused');
    assert.equal(r.body.announcement.refusedBy, 'dame');
    river = await jget(base, '/api/v1/trolls/pulse');
    assert.equal(river.body.announcements.length, 1, 'a refused announcement never appears');
    r = await jpost(base, '/api/v1/keepers/decide-pulse', { announcementId: ann2, action: 'place' }, dame);
    assert.equal(r.status, 409, 'a ruled announcement cannot be ruled again');
  });
});

/* ---------- pages ---------- */
test('pages: gate, plaza, commons serve; the keepers court stands behind the Table door', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    for (const p of ['/troll.html', '/troll', '/plaza.html', '/plaza', '/commons.html', '/commons']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 200, p);
      await r.text();
    }
    const gate = await (await fetch(base + '/troll.html')).text();
    assert.ok(gate.includes('THE TROLL GATE'), 'the gate stands (its title keeps the words)');
    // The wordless order (2026-11-28 ~18:31): the lesser-key truth is now
    // SHOWN, not said — a lit row of what the key opens and a struck row
    // of what it cannot: no mail, no number, no member-Talk. The sentence
    // itself survives in the row's aria-label (invisible text, for
    // screen readers — the honesty floor holds there).
    // THE SETTLEMENT (2026-11-28 ~18:45) overrides the wordless row on
    // one point: trolls hold a mailbox inside the kingdom now, so ✉
    // stands LIT (with ♡, the room that opened to them) and the struck
    // row keeps only the number and member-Talk. The truth rides the
    // row's aria-label, as before.
    assert.ok(gate.includes('holds a mailbox inside Macksie'), 'the mailbox truth rides the key row’s aria-label');
    assert.ok(gate.includes('cannot hold a number, or Talk'), 'the lesser-key truth rides the key row’s aria-label');
    const struck = gate.slice(gate.indexOf('class="struck"'), gate.indexOf('</p>', gate.indexOf('class="struck"')));
    for (const g of ['☎', 'ᚨ']) assert.ok(struck.includes('<span class="no">' + g + '</span>'), 'struck sign stands: ' + g);
    assert.ok(!struck.includes('<span class="no">✉</span>'), 'the envelope is no longer struck');
    assert.ok(gate.includes('ᚨ ⚔ ᛟ ∩ ✉ ♡'), 'the lit row shows what the key opens');
    const keepers = await (await fetch(base + '/the-keepers')).text();
    assert.ok(keepers.includes('THE ROUND TABLE'), 'the keepers queue is the Round Table’s court (settlement, 2026-11-28)');
    const tablet = await (await fetch(base + '/')).text();
    // WAVE 1 (2026-12-01, the 33-module order) supersedes the
    // unlisted-keepers pin: 13 THE TABLE is a canonical space and its
    // public face IS the Round Table court, so the porch now links
    // /the-keepers openly — as the Table door on the grid and a chip.
    assert.ok(tablet.includes('href="/keepers"'), 'the centre of the lapis grid links the Round Table court in the open (UI-Overhaul)');
    // The theme pass deferred this; the founder then decided (2026-11-28,
    // the sigil landing): the Bridge is one of the nine doors on the Tablet.
    // The wordless order signs it ∩ — the label lives in its aria-label.
    // THE PORCH (founder's homepage plan 2026-11-29 ~16:00, presentation
    // law ~20:07) superseded the sigil bar: the butterfly itself is the
    // menu. WAVE 1 re-keys that menu to THIRTY-THREE.md: fifteen doors
    // on their canonical spaces — the Write chip (ᚦ, the Troll Gate)
    // stands among the chips, and 29 MEET is a door in its own right.
    // (2026-12-02, header-convergence lane: the Troll Gate link prefix is
    // the room's own sign ᚦ everywhere, superseding the ∩ bridge sign on
    // links — the founder's one-header-system order.)
    // THE ONE-VIEWPORT PORCH (founder's order 2026-12-02 ~19:24)
    // supersedes the chips: the porch's link to the Troll Gate is now
    // the login box's own gate button — a signed-in member's way in —
    // and the doors stand in the grid's table alone.
    assert.ok(tablet.includes('href="/troll"'), 'the lapis home links the Troll Gate (Start without an account)');
    assert.ok(!tablet.includes('>ᚦ<'), 'the Write chip is struck from the porch');
    assert.ok(!tablet.includes('THE BRIDGE?'), 'the Bridge door carries no word label');
    assert.ok(tablet.includes('href="/meet"'), 'Talk is a tile on the lapis grid and opens Meet');
    // The porch read-faces speak on failure too (the Harp law, extended
    // 2026-11-30 by the no-account porch pass): a failed read lands a
    // plain sentence in the gate's three public regions and on the
    // Plaza and the Commons — never a "Loading…" left standing, never
    // the honest empty left wearing a failure's place.
    for (const k of ['trollBoardUnreadable', 'trollShopsUnreadable', 'trollRiverUnreadable'])
      assert.ok(gate.includes('data-i18n="' + k + '"'), 'the gate’s failed read speaks: ' + k);
    assert.ok(gate.includes('The board could not be read.'), 'the gate’s board failure speaks in plain words');
    const plaza = await (await fetch(base + '/plaza')).text();
    assert.ok(plaza.includes('data-i18n="plazaUnreadable"') && plaza.includes('The posts could not be read.'), 'the plaza’s failed read speaks in plain words');
    const commons = await (await fetch(base + '/commons')).text();
    assert.ok(commons.includes('data-i18n="commonsUnreadable"') && commons.includes('The posts could not be read.'), 'the commons’ failed read speaks in plain words');
  });
});

/* ---------- the troll key in the app (Slice 2): body tokens + my posts ---------- */
test('app key: login and reset carry the token in the body; posts/mine shows every state', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const a = await makeTroll(base, 'app@example.com', 'Apptroll');
    // login: the body carries the fresh key, and the key works as Bearer
    let r = await jpost(base, '/api/v1/trolls/login', { email: 'app@example.com', password: 'under-the-bridge-9' });
    assert.equal(r.status, 200);
    assert.ok(r.body.token, 'login returns the session token in the body');
    const appAuth = { Authorization: `Bearer ${r.body.token}` };
    let me = await jget(base, '/api/v1/trolls/me', appAuth);
    assert.equal(me.status, 200, 'the body token opens /me');
    assert.equal(me.body.name, 'Apptroll');
    // the login rotated the key: the confirm-era token is dead
    me = await jget(base, '/api/v1/trolls/me', a.auth);
    assert.equal(me.status, 401, 'login rotation kills the old key');
    // posts/mine: refused without a key
    r = await jget(base, '/api/v1/trolls/posts/mine');
    assert.equal(r.status, 401, 'my posts need the key');
    // waiting: a fresh post stands visible and unplaced
    const p1 = await jpost(base, '/api/v1/trolls/posts', { text: 'waiting on the table' }, appAuth);
    const p2 = await jpost(base, '/api/v1/trolls/posts', { text: 'for the fire' }, appAuth);
    const p3 = await jpost(base, '/api/v1/trolls/posts', { text: 'for the hold' }, appAuth);
    let mine = await jget(base, '/api/v1/trolls/posts/mine', appAuth);
    assert.equal(mine.status, 200);
    assert.equal(mine.body.posts.length, 3);
    const w = mine.body.posts.find((p) => p.id === p1.body.post.id);
    assert.equal(w.status, 'visible');
    assert.equal(w.placements.plaza, null);
    assert.equal(w.placements.commons, null);
    // placed: the Table sets one in the Plaza, attributed
    const knight = await keeperCookie(base, KNIGHT_KEY);
    await jpost(base, '/api/v1/keepers/decide', { postId: p1.body.post.id, action: 'plaza' }, knight);
    mine = await jget(base, '/api/v1/trolls/posts/mine', appAuth);
    const pl = mine.body.posts.find((p) => p.id === p1.body.post.id);
    assert.equal(pl.placements.plaza.by, 'knight', 'my posts carry the placement and its actor');
    assert.equal(pl.placedPlaza, true);
    // refused: rejected by the Table — invisible in public, met here as ✕
    const dame = await keeperCookie(base, DAME_KEY);
    await jpost(base, '/api/v1/keepers/decide', { postId: p2.body.post.id, action: 'reject' }, dame);
    mine = await jget(base, '/api/v1/trolls/posts/mine', appAuth);
    const rf = mine.body.posts.find((p) => p.id === p2.body.post.id);
    assert.equal(rf.status, 'rejected');
    assert.equal(rf.rejectedBy, 'dame');
    const board = await jget(base, '/api/v1/trolls/board');
    assert.ok(!board.body.posts.some((p) => p.id === p2.body.post.id), 'the refused post stands on no public wall');
    // held: three distinct reports hold the third post
    for (let i = 0; i < 3; i++) {
      const rep = await makeTroll(base, `hr${i}@example.com`, `Holdrep${i}`);
      await jpost(base, `/api/v1/trolls/posts/${p3.body.post.id}/report`, { reason: 'spam' }, rep.auth);
    }
    mine = await jget(base, '/api/v1/trolls/posts/mine', appAuth);
    const hd = mine.body.posts.find((p) => p.id === p3.body.post.id);
    assert.equal(hd.status, 'held', 'the poster can meet the held state');
    // another troll's wall is their own
    const other = await makeTroll(base, 'other@example.com', 'Otherone');
    const theirs = await jget(base, '/api/v1/trolls/posts/mine', other.auth);
    assert.equal(theirs.body.posts.length, 0, 'my posts are only ever mine');
    // recovery: the reset answer carries a fresh key in the body too
    r = await jpost(base, '/api/v1/trolls/recover', { email: 'app@example.com' });
    assert.equal(r.status, 200);
    assert.ok(r.body.devResetUrl, 'dev reset link present without SMTP');
    const resetToken = new URL(r.body.devResetUrl).searchParams.get('token');
    r = await jpost(base, '/api/v1/trolls/reset', { token: resetToken, password: 'a-new-word-for-the-road' });
    assert.equal(r.status, 200);
    assert.ok(r.body.token, 'reset returns the fresh session token in the body');
    me = await jget(base, '/api/v1/trolls/me', { Authorization: `Bearer ${r.body.token}` });
    assert.equal(me.status, 200, 'the reset key opens /me');
    me = await jget(base, '/api/v1/trolls/me', appAuth);
    assert.equal(me.status, 401, 'the reset killed the pre-reset key');
  });
});

/* ---------- the plain save (no-login build): name and password only ---------- */
test('save: a name and a password are enough, signed in at once, no address, no tick box', async () => {
  await withServer({}, async (base, dir) => {
    const ip = { 'X-Forwarded-For': '10.7.0.1' };
    const r = await jpost(base, '/api/v1/trolls/signup', { name: 'Plainsaver', password: 'under-the-bridge-9' }, ip);
    assert.equal(r.status, 201, JSON.stringify(r.body));
    assert.equal(r.body.status, 'confirmed');
    assert.ok(r.body.token, 'the session comes back with the save');
    const rec = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8')).trolls[0];
    assert.ok(!('email' in rec) && !('consent' in rec), 'nothing about an address is kept');
    assert.ok(!JSON.stringify(rec).includes('under-the-bridge-9'), 'the password is never stored plain');
    const me = await jget(base, '/api/v1/trolls/me', { Authorization: `Bearer ${r.body.token}` });
    assert.equal(me.status, 200);
    let again = await jpost(base, '/api/v1/trolls/login', { name: 'plainsaver', password: 'under-the-bridge-9' }, ip);
    assert.equal(again.status, 200, 'sign in by name');
    again = await jpost(base, '/api/v1/trolls/login', { name: 'plainsaver', password: 'wrong-wrong-wrong' }, ip);
    assert.equal(again.status, 401);
    again = await jpost(base, '/api/v1/trolls/signup', { name: 'PLAINSAVER', password: 'under-the-bridge-9' }, { 'X-Forwarded-For': '10.7.0.2' });
    assert.equal(again.status, 409, 'the name is spoken for');
    again = await jpost(base, '/api/v1/trolls/signup', { name: 'Shortie', password: 'short' }, ip);
    assert.equal(again.status, 422, 'the password rule still holds');
  });
});

test('save: a mask saved by name carries its post over, and only the holder of the key can do it', async () => {
  await withServer(KEEPER_ENV, async (base, dir) => {
    const ip = { 'X-Forwarded-For': '10.7.1.1' };
    const posted = await jpost(base, '/api/v1/trolls/mayfly/post', { name: 'Carrycat', text: 'written before any account' }, ip);
    assert.equal(posted.status, 201, JSON.stringify(posted.body));
    const key = posted.body.maskKey;
    assert.ok(key, 'the mask key was handed out: ' + JSON.stringify(posted.body));
    const before = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    const theft = await jpost(base, '/api/v1/trolls/signup', { name: 'Carrycat', password: 'under-the-bridge-9' }, { 'X-Forwarded-For': '10.7.1.2' });
    assert.equal(theft.status, 409, 'no key, no claim');
    const saved = await jpost(base, '/api/v1/trolls/signup', { name: 'Carrycat', password: 'under-the-bridge-9', maskKey: key }, ip);
    assert.equal(saved.status, 201, JSON.stringify(saved.body));
    const after = JSON.parse(fs.readFileSync(path.join(dir, 'trolls.json'), 'utf8'));
    assert.equal(after.trolls.length, before.trolls.length, 'the mask became the account; no second record');
    assert.equal(after.trolls[0].id, before.trolls[0].id);
    assert.deepEqual(after.posts, before.posts, 'every post is exactly as it was');
    assert.equal(after.posts[0].trollId, after.trolls[0].id);
    const me = await jget(base, '/api/v1/trolls/me', { Authorization: `Bearer ${saved.body.token}` });
    assert.equal(me.status, 200);
    assert.equal(me.body.name, 'Carrycat');
    assert.equal(me.body.quota.postsUsed, 1, 'the post counts as mine');
  });
});

test('save: what a name-only account writes is held until the Table places it', async () => {
  await withServer({}, async (base) => {
    const ip = { 'X-Forwarded-For': '10.7.3.1' };
    const saved = await jpost(base, '/api/v1/trolls/signup', { name: 'Quietone', password: 'under-the-bridge-9' }, ip);
    const auth = { Authorization: `Bearer ${saved.body.token}` };
    const r = await jpost(base, '/api/v1/trolls/posts', { text: 'not yet read' }, auth);
    assert.equal(r.status, 201, JSON.stringify(r.body));
    assert.equal(r.body.held, true);
    const board = await jget(base, '/api/v1/trolls/posts');
    assert.ok(!JSON.stringify(board.body).includes('not yet read'), 'not on the public board');
  });
});

test('save: name-only accounts are paced per corner', async () => {
  await withServer({}, async (base) => {
    let last = 0;
    for (let i = 0; i < 8 && last !== 429; i++) {
      last = (await jpost(base, '/api/v1/trolls/signup', { name: 'Flood' + i, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': '10.7.2.1' })).status;
    }
    assert.equal(last, 429);
  });
});
