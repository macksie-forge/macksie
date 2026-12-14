'use strict';
/* OPEN DOORS (Lane G): saving a troll takes a name and a password and
   nothing else, and the Round Table stays invite-only. A freshly saved
   troll holds no keeper standing on any road that checks it — queue,
   every decide road, claims, stamps, the Daily Question, Herald rulings,
   board petitions. Public content reads signed out, and every public
   piece wears a share link. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn } = require('node:child_process');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const KNIGHT_KEY = 'knight-opendoors-word';
let portSeq = 46700;
async function withServer(fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-opendoors-'));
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
async function savedByName(base, name) {
  const r = await call(base, 'POST', '/api/v1/trolls/signup', { name, password: 'under-the-bridge-9' }, { 'X-Forwarded-For': `10.9.0.${++ipSeq}` });
  assert.equal(r.status, 201, JSON.stringify(r.body));
  assert.equal(r.body.status, 'confirmed', 'a name and a password sign you in at once — no invite, no pass file, no email');
  return { Authorization: `Bearer ${r.body.token}` };
}
const page = (f) => fs.readFileSync(path.join(__dirname, '..', 'public', f), 'utf8');

test('a troll saved by name and password holds no roundtable power anywhere', async () => {
  await withServer(async (base) => {
    const ann = await savedByName(base, 'bramble');
    const me = await call(base, 'GET', '/api/v1/trolls/me', null, ann);
    assert.equal(me.status, 200);
    assert.ok(!/keeper|knight|dame|roundtable/i.test(JSON.stringify(me.body.troll || me.body).replace(/"standing[^,]*/g, '')) || me.body.keeper !== true, 'no keeper flag on a saved troll');
    // Every keeper road refuses, with a session and without.
    const keeperRoads = [
      ['GET', '/api/v1/keepers/queue'],
      ['POST', '/api/v1/keepers/decide'],
      ['POST', '/api/v1/keepers/decide-application'],
      ['POST', '/api/v1/keepers/decide-meet'],
      ['POST', '/api/v1/keepers/decide-shop'],
      ['POST', '/api/v1/keepers/decide-pulse'],
      ['POST', '/api/v1/keepers/claims/revoke'],
      ['POST', '/api/v1/keepers/claims/resolve'],
      ['POST', '/api/v1/keepers/boards/decide'],
      ['POST', '/api/v1/trolls/keeper/herald'],
    ];
    for (const [method, p] of keeperRoads) {
      for (const headers of [ann, {}]) {
        const r = await call(base, method, p, { id: 'x', decision: 'place' }, headers);
        assert.ok(r.status === 401 || r.status === 403, `${method} ${p} must refuse a saved troll: ${r.status}`);
      }
    }
    // Stamps and the Daily Question stay the knights' and dames'.
    assert.equal((await call(base, 'POST', '/api/v1/proof/claims/none/stamp', { verdict: 'FALSE', key_evidence: [] }, ann)).status === 200, false);
    const daily = await call(base, 'POST', '/api/v1/tally/daily', { question: 'Tea or coffee?', choices: [{ label: 'Tea' }, { label: 'Coffee' }] }, ann);
    assert.equal(daily.status, 403, JSON.stringify(daily.body));
    // A saved troll may apply to the Table — an application is a knock, not a seat.
    // Nothing it can call turns into a seat without a keeper's decision.
    const asked = await call(base, 'POST', '/api/v1/trolls/apply', { why: 'I knock.' }, ann);
    assert.notEqual(asked.body && asked.body.keeper, true);
  });
});

test('public content reads signed out', async () => {
  await withServer(async (base) => {
    for (const p of ['/api/v1/trolls/herald', '/api/v1/trolls/plaza', '/api/v1/trolls/commons', '/api/v1/trolls/ivy', '/api/v1/trolls/harp', '/api/v1/library', '/api/v1/boards', '/api/v1/tally/home', '/api/v1/proof/home', '/api/v1/trolls/shops', '/api/v1/trolls/pulse', '/herald', '/library', '/ivy', '/harp', '/plaza', '/tally', '/proof', '/forge', '/boards', '/commons']) {
      const r = await fetch(base + p);
      assert.equal(r.status, 200, `${p} must read without a session`);
    }
    const share = await fetch(base + '/share.js');
    assert.equal(share.status, 200);
  });
});

test('every public list wears a share link, and the sign-up copy says plainly what saving is', () => {
  for (const f of ['herald.html', 'plaza.html', 'ivy.html', 'harp.html', 'library.html', 'boards.html', 'commons.html']) {
    const src = page(f);
    assert.match(src, /data-share/, `${f} marks its items for a link`);
    assert.match(src, /<script src="\/share\.js"><\/script>/, `${f} loads the share links`);
  }
  const js = page('share.js');
  assert.match(js, /Copy link/);
  assert.ok(!/fetch\(|XMLHttpRequest|sendBeacon|analytics/i.test(js), 'a share link counts nothing and sends nothing');
  const gate = page('troll.html');
  assert.match(gate, /no invite, no pass file/);
  assert.match(gate, /unless they sit at the Round Table/);
  assert.match(gate, /does not change your rank/);
  assert.match(gate, /sin invitación ni archivo de pase/);
  assert.match(gate, /ni invitation ni fichier/);
  assert.match(gate, /keine Einladung, keine Pass-Datei/);
  assert.match(gate, /sem convite nem ficheiro de passe/);
});
