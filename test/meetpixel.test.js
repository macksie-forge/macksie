'use strict';
/* MEET PIXELATION — the blur at the byte level (the hardening of
   MEET-COURTING-PROPOSAL §4's named debt, 2026-11-30): the photo road
   serves the whole face ONLY to its owner and to a match whose
   thread has cleared 33 messages each way. Everyone else receives
   the pixelated derivative — the photo averaged down to a coarse
   grid by ffmpeg, so the detail is not in the served bytes at all.
   A face that cannot be pixelated is refused, never served whole. */
const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const crypto = require('node:crypto');
const { spawn, execFileSync } = require('node:child_process');

const sha256 = (s) => crypto.createHash('sha256').update(s).digest('hex');
const PW = 'under-the-bridge-9';

let portSeq = 44980;
async function withServer(extraEnv, fn) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'macksie-meetpix-'));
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

let ipSeq = 0;
const freshIp = () => `10.9.${(ipSeq >> 8) & 255}.${++ipSeq & 255}`;
async function jpost(base, p, body, headers) {
  const r = await fetch(base + p, { method: 'POST', headers: { 'Content-Type': 'application/json', ...(headers || {}) }, body: JSON.stringify(body || {}) });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function jget(base, p, headers) {
  const r = await fetch(base + p, { headers: headers || {} });
  return { status: r.status, body: await r.json().catch(() => ({})) };
}
async function makeTroll(base, email, name) {
  const r = await jpost(base, '/api/v1/trolls/signup', { email, name, consent: true, password: PW }, { 'X-Forwarded-For': freshIp() });
  assert.equal(r.status, 201, `signup ${name}`);
  const conf = await fetch(r.body.devConfirmUrl);
  const cookies = conf.headers.getSetCookie ? conf.headers.getSetCookie() : [];
  const cookie = cookies.find((c) => c.startsWith('macksie_troll='));
  const token = decodeURIComponent(cookie.split(';')[0].split('=')[1]);
  await conf.text();
  return { token, name, auth: { Authorization: `Bearer ${token}` } };
}
/* A real, detailed photo — ffmpeg's own test pattern, full of fine
   detail a mosaic must destroy. */
function realPhoto() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'meetpix-src-'));
  const file = path.join(dir, 'face.png');
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'testsrc2=size=240x180:rate=1', '-frames:v', '1', '-y', file]);
  const buf = fs.readFileSync(file);
  fs.rmSync(dir, { recursive: true, force: true });
  return buf;
}
const fakePng = (n) => { const b = Buffer.alloc(Math.max(n, 8)); b.write('\x89PNG\r\n\x1a\n', 0, 'latin1'); return b; };
async function enterRoom(base, t) {
  const r = await jpost(base, '/api/v1/meet/enter', { oath: true }, t.auth);
  assert.equal(r.status, 200, 'the oath opens the room');
}
async function maskedWith(base, t, symbols, buf) {
  await enterRoom(base, t);
  const up = await fetch(base + '/api/v1/meet/photo', { method: 'POST', headers: { ...t.auth, 'Content-Type': 'image/png' }, body: buf });
  assert.equal(up.status, 201, 'face accepted');
  const photo = await up.json();
  const r = await jpost(base, '/api/v1/meet/profile', { symbols, photoId: photo.id }, t.auth);
  assert.equal(r.status, 200, 'mask set');
  return photo.id;
}
async function getPhoto(base, t, id) {
  const r = await fetch(base + `/api/v1/meet/photo?id=${id}`, { headers: t.auth });
  return { status: r.status, type: r.headers.get('content-type'), buf: Buffer.from(await r.arrayBuffer()) };
}

test('meet pixelation: a stranger is served the mosaic, never the face', async () => {
  await withServer({}, async (base, dir) => {
    const face = realPhoto();
    const a = await makeTroll(base, 'a@example.com', 'Pixel One');
    const b = await makeTroll(base, 'b@example.com', 'Pixel Two');
    const photoId = await maskedWith(base, a, ['✶', '☾', '❧'], face);
    await maskedWith(base, b, ['⚒', '◎', 'ᚦ'], fakePng(64));
    // the derivative stands beside the original from the upload
    assert.ok(fs.existsSync(path.join(dir, 'meet-media', `${photoId}.pxl.png`)), 'the derivative is made at upload');
    // a stranger to the pair: the mosaic, not the face
    const got = await getPhoto(base, b, photoId);
    assert.equal(got.status, 200);
    assert.equal(got.type, 'image/png', 'the derivative is a png');
    assert.ok(!got.buf.equals(face), 'the served bytes are NOT the original');
    assert.ok(got.buf.length < face.length, 'the mosaic carries far less than the face');
    assert.equal(got.buf.toString('latin1', 0, 8), '\x89PNG\r\n\x1a\n', 'the served bytes are a real png');
    // the owner is always served their own whole face
    const own = await getPhoto(base, a, photoId);
    assert.equal(own.status, 200);
    assert.ok(own.buf.equals(face), 'the owner is served the original bytes');
    // no key at all: no face of any kind
    const anon = await fetch(base + `/api/v1/meet/photo?id=${photoId}`);
    assert.equal(anon.status, 401, 'no key, no face');
  });
});

test('meet pixelation: the face clears at the byte level at 33 each way — for that pair only', async () => {
  await withServer({}, async (base) => {
    const face = realPhoto();
    const a = await makeTroll(base, 'a@example.com', 'Climber A');
    const b = await makeTroll(base, 'b@example.com', 'Climber B');
    const c = await makeTroll(base, 'c@example.com', 'Climber C');
    const photoId = await maskedWith(base, a, ['✶', '☾', '❧'], face);
    await maskedWith(base, b, ['⚒', '◎', 'ᚦ'], fakePng(64));
    await maskedWith(base, c, ['☼', '△', '∩'], fakePng(64));
    // match A and B
    const bCard = (await jget(base, '/api/v1/meet/cards', a.auth)).body.cards.find((x) => x.name === 'Climber B');
    await jpost(base, '/api/v1/meet/like', { profileId: bCard.profileId }, a.auth);
    const aCard = (await jget(base, '/api/v1/meet/cards', b.auth)).body.cards.find((x) => x.name === 'Climber A');
    const like = await jpost(base, '/api/v1/meet/like', { profileId: aCard.profileId }, b.auth);
    assert.equal(like.body.matched, true);
    const threadId = like.body.threadId;
    // a match alone does not clear the face
    let got = await getPhoto(base, b, photoId);
    assert.ok(!got.buf.equals(face), 'matched but unclimbed: still the mosaic');
    // 32 each way — still the mosaic
    for (let i = 0; i < 32; i++) {
      await jpost(base, '/api/v1/meet/thread/send', { threadId, text: `a${i}` }, a.auth);
      await jpost(base, '/api/v1/meet/thread/send', { threadId, text: `b${i}` }, b.auth);
    }
    got = await getPhoto(base, b, photoId);
    assert.ok(!got.buf.equals(face), '32 each way is not 33: still the mosaic');
    // the 33rd each way — the whole face, byte for byte
    await jpost(base, '/api/v1/meet/thread/send', { threadId, text: 'a32' }, a.auth);
    got = await getPhoto(base, b, photoId);
    assert.ok(!got.buf.equals(face), 'one side at 33 is not both');
    await jpost(base, '/api/v1/meet/thread/send', { threadId, text: 'b32' }, b.auth);
    got = await getPhoto(base, b, photoId);
    assert.equal(got.status, 200);
    assert.ok(got.buf.equals(face), '33 each way: the partner is served the original bytes');
    // clearance is the pair's, not the room's: C still gets the mosaic
    got = await getPhoto(base, c, photoId);
    assert.equal(got.status, 200);
    assert.ok(!got.buf.equals(face), 'a stranger to the pair still gets the mosaic');
  });
});

test('meet pixelation: a face that cannot be pixelated is refused, never served whole', async () => {
  await withServer({}, async (base) => {
    const a = await makeTroll(base, 'a@example.com', 'Broken Face');
    const b = await makeTroll(base, 'b@example.com', 'Would Look');
    // the old fixture shape: a PNG by its magic bytes only — no codec
    // on earth can make a mosaic of it, so no mosaic may be served,
    // and the original must not leak in its place.
    const photoId = await maskedWith(base, a, ['✶', '☾', '❧'], fakePng(64));
    await enterRoom(base, b);
    const got = await getPhoto(base, b, photoId);
    assert.equal(got.status, 503, 'no derivative can be made: the road refuses');
    assert.ok(!got.buf.equals(fakePng(64)), 'the original bytes never leave');
    // the owner's own road is untouched by the refusal
    const own = await getPhoto(base, a, photoId);
    assert.equal(own.status, 200);
    assert.ok(own.buf.equals(fakePng(64)), 'the owner is served their own bytes');
  });
});

test('meet pixelation: a hidden mask\'s face stays match-only at the byte level', async () => {
  await withServer({}, async (base) => {
    const face = realPhoto();
    const a = await makeTroll(base, 'a@example.com', 'Hidden Face');
    const b = await makeTroll(base, 'b@example.com', 'Not A Match');
    const photoId = await maskedWith(base, a, ['💀', '⚔', '≋'], face);
    await enterRoom(base, b);
    for (let i = 0; i < 3; i++) {
      const t = await makeTroll(base, `r${i}@example.com`, `Lookout${i}`);
      await enterRoom(base, t);
      const card = (await jget(base, '/api/v1/meet/cards', t.auth)).body.cards.find((x) => x.name === 'Hidden Face');
      await jpost(base, '/api/v1/meet/report', { profileId: card.profileId, reason: 'spam' }, t.auth);
    }
    const got = await getPhoto(base, b, photoId);
    assert.equal(got.status, 404, 'hidden and unmatched: no face, not even the mosaic');
    const own = await getPhoto(base, a, photoId);
    assert.equal(own.status, 200);
    assert.ok(own.buf.equals(face), 'the owner still holds their own face');
  });
});
