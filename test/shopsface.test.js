'use strict';
/* The shop face (website lane item 3): the missing own-announcements
   road (GET /api/v1/trolls/pulse/mine) and the served troll.html's
   shop + Pulse wiring. The shop/Pulse server machinery itself is
   pinned in test/trolls.test.js; this file pins the new road's
   discipline and that the face speaks to the real roads. */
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
const KEEPER_ENV = { MACKSIE_KEEPER_KNIGHT_SHA256: sha256(KNIGHT_KEY), MACKSIE_KEEPER_DAME_SHA256: sha256(DAME_KEY) };

let portSeq = 48310; // was 44310, shared with ivyharp.test.js
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-shopsface-'));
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
  const ip = `10.7.0.${++ipSeq}`; // the gate rate-limits per IP; each troll knocks from its own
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

test('pulse/mine: keyless 401; own announcements only, own view, held at birth', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    let r = await jget(base, '/api/v1/trolls/pulse/mine');
    assert.equal(r.status, 401, 'keyless mine refused');
    assert.equal(r.body.error, 'No troll key.', 'the house refusal, exactly as heraldMine speaks it');

    const a = await makeTroll(base, 'crier-a@example.com', 'CrierA');
    const b = await makeTroll(base, 'crier-b@example.com', 'CrierB');
    r = await jpost(base, '/api/v1/trolls/announce', { title: 'Fresh mugs', words: 'From the kiln.', listing_id: 'mug' }, a.auth);
    assert.equal(r.status, 201);
    const annA = r.body.announcement.id;
    r = await jpost(base, '/api/v1/trolls/announce', { title: 'Songs tonight', words: 'Under the bridge.' }, b.auth);
    assert.equal(r.status, 201);
    const annB = r.body.announcement.id;

    // A sees only A's, in own view, held at birth
    r = await jget(base, '/api/v1/trolls/pulse/mine', a.auth);
    assert.equal(r.status, 200);
    assert.deepEqual(r.body.announcements.map((x) => x.id), [annA], 'only the caller’s own announcements');
    const mine = r.body.announcements[0];
    assert.equal(mine.state, 'held', 'born held, and mine says so');
    assert.equal(mine.placedBy, null);
    assert.equal(mine.refusedBy, null);
    assert.equal(mine.title, 'Fresh mugs');
    assert.equal(mine.listing_id, 'mug');
    // B's wall is B's alone; neither flows publicly yet
    r = await jget(base, '/api/v1/trolls/pulse/mine', b.auth);
    assert.deepEqual(r.body.announcements.map((x) => x.id), [annB]);
    let river = await jget(base, '/api/v1/trolls/pulse');
    assert.equal(river.body.announcements.length, 0, 'held announcements do not flow');

    // the Table places A's: mine still lists it, now placed + attributed, and the river carries it
    const knight = await keeperCookie(base, KNIGHT_KEY);
    r = await jpost(base, '/api/v1/keepers/decide-pulse', { announcementId: annA, action: 'place' }, knight);
    assert.equal(r.status, 200);
    r = await jget(base, '/api/v1/trolls/pulse/mine', a.auth);
    assert.equal(r.body.announcements.length, 1, 'a placed announcement stays on the keeper’s own bank');
    assert.equal(r.body.announcements[0].state, 'placed');
    assert.equal(r.body.announcements[0].placedBy, 'knight', 'placement attribution rides the own view');
    assert.ok(r.body.announcements[0].placedAt, 'placement time rides the own view');
    river = await jget(base, '/api/v1/trolls/pulse');
    assert.deepEqual(river.body.announcements.map((x) => x.id), [annA], 'the placed announcement flows on the public river');
    assert.ok(!('state' in river.body.announcements[0]), 'the public face carries no court state');

    // the Table refuses B's: mine reads refused + attributed; the river never carries it
    const dame = await keeperCookie(base, DAME_KEY);
    r = await jpost(base, '/api/v1/keepers/decide-pulse', { announcementId: annB, action: 'refuse' }, dame);
    assert.equal(r.status, 200);
    r = await jget(base, '/api/v1/trolls/pulse/mine', b.auth);
    assert.equal(r.body.announcements[0].state, 'refused');
    assert.equal(r.body.announcements[0].refusedBy, 'dame', 'refusal attribution rides the own view');
    assert.ok(r.body.announcements[0].refusedAt, 'refusal time rides the own view');
    river = await jget(base, '/api/v1/trolls/pulse');
    assert.deepEqual(river.body.announcements.map((x) => x.id), [annA], 'a refused announcement never reaches the river');
  });
});

test('pulse/mine: newest first on the keeper’s own bank', async () => {
  await withServer(KEEPER_ENV, async (base) => {
    const t = await makeTroll(base, 'order@example.com', 'Orderly');
    const ids = [];
    for (const title of ['First cry', 'Second cry', 'Third cry']) {
      const r = await jpost(base, '/api/v1/trolls/announce', { title, words: '' }, t.auth);
      assert.equal(r.status, 201);
      ids.push(r.body.announcement.id);
    }
    const r = await jget(base, '/api/v1/trolls/pulse/mine', t.auth);
    assert.deepEqual(r.body.announcements.map((x) => x.id), ids.slice().reverse(), 'newest first');
  });
});

test('the served face: troll.html speaks to the shop and Pulse roads', async () => {
  await withServer({}, async (base) => {
    const r = await fetch(base + '/troll.html');
    assert.equal(r.status, 200);
    const html = await r.text();
    for (const road of ['/api/v1/trolls/shops', '/api/v1/trolls/pulse', '/api/v1/trolls/pulse/mine', '/api/v1/trolls/announce']) {
      assert.ok(html.includes(road), 'the face wires the road: ' + road);
    }
    assert.ok(html.includes('/api/v1/trolls/shop'), 'the face wires the shop keeping road');
    assert.ok(!html.includes('⤒'), 'the shops sign ⤒ is gone, it drew as an empty box on devices without the glyph (2026-12-07)');
    assert.ok(html.includes('≋'), 'the Pulse sign stands on the page');
  });
});
