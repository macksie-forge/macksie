'use strict';
/* Troll zero-friction entry — the mayfly road (loop item, 2026-11-30).
   A stranger posts FIRST: the act of posting mints a mask (a name and
   a key this device holds). Mask posts are born HELD; the Round Table
   places them before they stand. The hard limits mirror the account
   road: 3 posts a rolling day, audio ≤3 MiB, video ≤9 MiB, ≤33 MiB of
   stored media. A mask holds no mail, no shop, no board petition —
   the account roads refuse it. Saving is claiming: the signup road,
   given the device key, converts the mask record itself into the
   account, so the posts and the standing carry. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-test-word';
const DAME_KEY = 'dame-test-word';

let portSeq = 47380; // was 44380, shared with herald.test.js (port collisions under parallel runs)
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-mayfly-'));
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
async function keeperCookie(base, key) {
  const r = await fetch(base + '/api/v1/keepers/auth', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ key }) });
  assert.equal(r.status, 200, `keeper auth: ${r.status}`);
  const cookies = r.headers.getSetCookie ? r.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_keeper='));
  assert.ok(cookie, 'keeper cookie set');
  await r.json();
  return { Cookie: cookie.split(';')[0] };
}
let ipSeq = 0;
const freshIp = () => ({ 'X-Forwarded-For': `10.7.0.${++ipSeq}` });

/* Mint a mask by posting; returns {key, auth, name}. */
async function makeMask(base, name, text) {
  const r = await jpost(base, '/api/v1/trolls/mayfly/post', { name, text: text || 'a first word from the road' }, freshIp());
  assert.equal(r.status, 201, `mayfly mint ${name}: ${JSON.stringify(r.body)}`);
  assert.ok(r.body.maskKey, 'the key is shown once, at the mint');
  assert.equal(r.body.mask.name, name);
  assert.equal(r.body.post.status, 'held', 'a mask post is born held');
  return { key: r.body.maskKey, auth: { Authorization: `Bearer ${r.body.maskKey}` }, name, post: r.body.post };
}

test('mayfly: post first mints the mask; the post is born held and nowhere public', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const m = await makeMask(base, 'Roadside Fox', 'hello from the porch');
    // Nowhere public: not on the board, not placed anywhere.
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts.length, 0, 'a held mask post is not on the board');
    const plaza = await jget(base, '/api/v1/trolls/plaza');
    assert.equal(plaza.body.posts.length, 0);
    // The device sees its own post, held, under its key.
    const mine = await jget(base, '/api/v1/trolls/mayfly/mine', m.auth);
    assert.equal(mine.status, 200);
    assert.equal(mine.body.name, 'Roadside Fox');
    assert.equal(mine.body.posts.length, 1);
    assert.equal(mine.body.posts[0].status, 'held');
    assert.equal(mine.body.reputation, 0, 'a held post lends no standing');
    // No key, no shelf.
    const keyless = await jget(base, '/api/v1/trolls/mayfly/mine');
    assert.equal(keyless.status, 401);
    // A second post rides the key — no name needed, no second key minted.
    const second = await jpost(base, '/api/v1/trolls/mayfly/post', { text: 'second word' }, { ...m.auth, ...freshIp() });
    assert.equal(second.status, 201, JSON.stringify(second.body));
    assert.equal(second.body.maskKey, undefined, 'the key is shown once only');
    assert.equal(second.body.post.status, 'held');
    // A wrong name under a held key is refused in plain words.
    const clash = await jpost(base, '/api/v1/trolls/mayfly/post', { name: 'Other Name', text: 'x' }, { ...m.auth, ...freshIp() });
    assert.equal(clash.status, 409);
    assert.match(clash.body.error, /already wears the mask/);
    // An unknown key is refused, and mints nothing.
    const stranger = await jpost(base, '/api/v1/trolls/mayfly/post', { text: 'x' }, { Authorization: 'Bearer not-a-key', ...freshIp() });
    assert.equal(stranger.status, 401);
  });
});

test('mayfly: names are guarded, collisions with accounts and with other masks', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    await makeMask(base, 'Taken Mask');
    const again = await jpost(base, '/api/v1/trolls/mayfly/post', { name: 'taken mask', text: 'x' }, freshIp());
    assert.equal(again.status, 409);
    assert.match(again.body.error, /already worn by another device/);
    const reserved = await jpost(base, '/api/v1/trolls/mayfly/post', { name: 'Knight', text: 'x' }, freshIp());
    assert.equal(reserved.status, 422, 'the troll-name rules ride the mint');
    const noname = await jpost(base, '/api/v1/trolls/mayfly/post', { text: 'x' }, freshIp());
    assert.ok(noname.status === 422 || noname.status === 400, 'a first post needs a mask name');
  });
});

test('mayfly: three posts a day is the whole rope', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const m = await makeMask(base, 'Rope Counter', 'one');
    for (const w of ['two', 'three']) {
      const r = await jpost(base, '/api/v1/trolls/mayfly/post', { text: w }, { ...m.auth, ...freshIp() });
      assert.equal(r.status, 201, JSON.stringify(r.body));
    }
    const fourth = await jpost(base, '/api/v1/trolls/mayfly/post', { text: 'four' }, { ...m.auth, ...freshIp() });
    assert.equal(fourth.status, 429);
    assert.match(fourth.body.error, /Three posts a day/);
    assert.equal(fourth.body.quota.postsLeft, 0);
  });
});

test('mayfly: media rides the same pouch, caps by kind, mint by upload', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    // A first offering mints the mask by the ?name= road.
    const wav = Buffer.concat([Buffer.from('RIFF'), Buffer.alloc(4, 0), Buffer.from('WAVE'), Buffer.alloc(64, 1)]);
    const up = await fetch(base + '/api/v1/trolls/mayfly/media?name=Sound%20Bearer', { method: 'POST', headers: { 'Content-Type': 'audio/wav', ...freshIp() }, body: wav });
    const upBody = await up.json();
    assert.equal(up.status, 201, JSON.stringify(upBody));
    assert.ok(upBody.maskKey, 'the upload mint shows the key once');
    assert.equal(upBody.kind, 'audio');
    const auth = { Authorization: `Bearer ${upBody.maskKey}` };
    // Post with the offering attached — born held like any mask post.
    const post = await jpost(base, '/api/v1/trolls/mayfly/post', { text: 'hear this', mediaId: upBody.id }, { ...auth, ...freshIp() });
    assert.equal(post.status, 201, JSON.stringify(post.body));
    assert.equal(post.body.post.status, 'held');
    assert.equal(post.body.post.media.id, upBody.id);
    // Another mask's offering is not yours to post.
    const other = await makeMask(base, 'Other Voice');
    const theft = await jpost(base, '/api/v1/trolls/mayfly/post', { text: 'mine now', mediaId: upBody.id }, { ...other.auth, ...freshIp() });
    assert.equal(theft.status, 422);
    // A lying offering is refused: text bytes under an audio mime.
    const lie = await fetch(base + '/api/v1/trolls/mayfly/media', { method: 'POST', headers: { 'Content-Type': 'audio/mpeg', ...auth, ...freshIp() }, body: Buffer.from('plain words, no music in them at all') });
    assert.equal(lie.status, 415);
    // Keyless media with no name mints nothing and is refused.
    const bare = await fetch(base + '/api/v1/trolls/mayfly/media', { method: 'POST', headers: { 'Content-Type': 'audio/wav', ...freshIp() }, body: wav });
    assert.equal(bare.status, 422);
  });
});

test('mayfly: the Table places a mask post before it stands, place and restore are different words', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const m = await makeMask(base, 'Waiting Words', 'place me');
    const keeper = await keeperCookie(base, KNIGHT_KEY);
    // The queue carries the post, marked as a mask post that never stood.
    const q = await jget(base, '/api/v1/keepers/queue', keeper);
    const qp = q.body.posts.find((p) => p.id === m.post.id);
    assert.ok(qp, 'the held mask post waits in the queue');
    assert.equal(qp.status, 'held');
    assert.equal(qp.wasPublic, false);
    assert.equal(qp.maskBorn, true);
    // Plaza before standing is refused, naming the first word.
    const early = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'plaza' }, keeper);
    assert.equal(early.status, 409);
    assert.match(early.body.error, /place is the word/);
    // Restore is the wrong word for a post that never stood.
    const wrong = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'restore' }, keeper);
    assert.equal(wrong.status, 409);
    assert.match(wrong.body.error, /place is the word/);
    // Place it: it stands on the board, attributed.
    const placed = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'place' }, keeper);
    assert.equal(placed.status, 200, JSON.stringify(placed.body));
    assert.equal(placed.body.post.status, 'visible');
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts.length, 1);
    assert.equal(board.body.posts[0].name, 'Waiting Words');
    // Placing again is refused — it already stands.
    const twice = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'place' }, keeper);
    assert.equal(twice.status, 409);
    // And now the old road works: the Table may set it on the Plaza.
    const plaza = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'plaza' }, keeper);
    assert.equal(plaza.status, 200, JSON.stringify(plaza.body));
    const mine = await jget(base, '/api/v1/trolls/mayfly/mine', m.auth);
    assert.equal(mine.body.reputation, 3, 'a placement earns its standing on the mask');
  });
});

test('mayfly: a rejected mask post is final and lends nothing', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const m = await makeMask(base, 'Brief Candle', 'snuff me');
    const keeper = await keeperCookie(base, DAME_KEY);
    const rej = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'reject' }, keeper);
    assert.equal(rej.status, 200);
    const mine = await jget(base, '/api/v1/trolls/mayfly/mine', m.auth);
    assert.equal(mine.body.posts[0].status, 'rejected');
    assert.equal(mine.body.posts[0].rejectedBy, 'dame');
    const board = await jget(base, '/api/v1/trolls/board');
    assert.equal(board.body.posts.length, 0);
    const place = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'place' }, keeper);
    assert.equal(place.status, 409);
    assert.match(place.body.error, /Rejected is final/);
  });
});

test('mayfly: a mask is not an account, the keyed roads refuse it', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const m = await makeMask(base, 'Small Key');
    for (const [method, p] of [['GET', '/api/v1/trolls/me'], ['GET', '/api/v1/trolls/posts/mine'], ['GET', '/api/v1/trolls/mail'], ['GET', '/api/v1/trolls/herald/mine']]) {
      const r = await jget(base, p, m.auth);
      assert.equal(r.status, 401, `${method} ${p} refuses a mask key`);
    }
    const post = await jpost(base, '/api/v1/trolls/posts', { text: 'through the account door' }, { ...m.auth, ...freshIp() });
    assert.equal(post.status, 401, 'the account post road refuses a mask key');
  });
});

test('mayfly: saving is claiming, the signup road with the device key converts the mask', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const m = await makeMask(base, 'Keeper To Be', 'words that must survive the claim');
    // Without the key, the name cannot be taken.
    const theft = await jpost(base, '/api/v1/trolls/signup', { email: 'thief@example.com', name: 'Keeper To Be', password: 'under-the-bridge-9', consent: true }, freshIp());
    assert.equal(theft.status, 409);
    assert.match(theft.body.error, /already worn/);
    // With the key, the claim proceeds as any signup — and it is the
    // SAME record: the held post and its future standing ride along.
    const claim = await jpost(base, '/api/v1/trolls/signup', { email: 'keeper@example.com', name: 'keeper to be', password: 'under-the-bridge-9', consent: true, maskKey: m.key }, freshIp());
    assert.equal(claim.status, 201, JSON.stringify(claim.body));
    assert.ok(claim.body.devConfirmUrl);
    const conf = await fetch(claim.body.devConfirmUrl);
    assert.equal(conf.status, 200);
    const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
    const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
    assert.ok(cookie, 'confirm sets the troll cookie');
    const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
    await conf.text();
    const auth = { Authorization: `Bearer ${token}` };
    const mine = await jget(base, '/api/v1/trolls/posts/mine', auth);
    assert.equal(mine.body.posts.length, 1, 'the mask post is the account’s post now');
    assert.equal(mine.body.posts[0].id, m.post.id);
    assert.equal(mine.body.posts[0].status, 'held');
    // The mayfly key is spent: the mask road no longer knows it.
    const ghost = await jget(base, '/api/v1/trolls/mayfly/mine', m.auth);
    assert.equal(ghost.status, 401);
    // And the account may knock the old way once the Table places it.
    const keeper = await keeperCookie(base, KNIGHT_KEY);
    const placed = await jpost(base, '/api/v1/keepers/decide', { postId: m.post.id, action: 'place' }, keeper);
    assert.equal(placed.status, 200);
    const me = await jget(base, '/api/v1/trolls/me', auth);
    assert.equal(me.body.name, 'keeper to be');
  });
});

test('mayfly: the porch face no longer carries the composer, the road lives on', () => {
  // Founder's homepage order 2026-12-02 ~19:24: the porch is the
  // grid and a login box, nothing else — the composer left the
  // porch face. The mayfly ROAD (post/media, the mask keeping) is
  // untouched and pinned by the API tests above; a mask's keeping
  // lives on the device and in the rooms that carry a composer.
  const html = fs.readFileSync(path.join(__dirname, '..', 'public', 'index.html'), 'utf8');
  for (const needle of ['mayflyForm', '/api/v1/trolls/mayfly/post', '/api/v1/trolls/mayfly/media', 'macksie-mask-v1']) {
    assert.ok(!html.includes(needle), `the porch has shed ${needle}`);
  }
});
